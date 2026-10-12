use std::{
    sync::Arc,
    time::Duration,
};

use proto::georuggine::{
    GetActiveTripRequest,
    PositionUpdate,
};

use tauri::{
    AppHandle,
    Emitter,
};

use tokio::{
    sync::Mutex,
    task::JoinHandle,
};

use tonic::Request;

use crate::{
    network::client::NetworkClient,
    randomwalker::{
        RandomWalker,
        RandomWalkerConfig,
    },
    state::{
        ClientState,
        Coordinate,
    },
};


const TRACKING_INTERVAL_SECS: u64 = 30;
const RETRY_INTERVAL_SECS: u64 = 5;


/*
 * Dati inviati alla UI ogni volta che
 * viene aggiornata la posizione.
 */
#[derive(Debug, Clone, serde::Serialize)]
pub struct TrackingUpdate {
    pub trip_id: String,
    pub status: String,
    pub position: Coordinate,
}


/*
 * Estrae lo stato restituito dal server
 * dal messaggio dell'Ack.
 *
 * Il server restituisce messaggi del tipo:
 *
 * "Posizione ricevuta. Stato: Moving"
 *
 * La macchina a stati rimane quindi
 * autorevole lato server.
 */
fn status_from_server_message(
    message: &str,
) -> Option<String> {
    if message.contains("Moving") {
        return Some(
            "MOVING".to_string()
        );
    }

    if message.contains("Stopped") {
        return Some(
            "STOPPED".to_string()
        );
    }

    if message.contains("Disconnected") {
        return Some(
            "DISCONNECTED".to_string()
        );
    }

    None
}


/*
 * Crea il task asincrono responsabile
 * dell'invio periodico delle coordinate.
 *
 * Il task:
 *
 * 1. genera una nuova posizione;
 * 2. la invia tramite SendPosition;
 * 3. aggiorna ClientState;
 * 4. notifica React tramite evento Tauri;
 * 5. attende 30 secondi;
 * 6. ripete.
 *
 * Se il server non è raggiungibile,
 * il client passa a DISCONNECTED e
 * ritenta la stessa posizione ogni 5 secondi.
 *
 * Se il server viene riavviato e perde
 * lo stato runtime del trip, il client
 * richiede il recupero del trip tramite
 * GetActiveTrip e poi riprende il tracking.
 */
pub fn spawn_tracking_task(
    app: AppHandle,
    client_state:
        Arc<Mutex<ClientState>>,
    network:
        NetworkClient,
    token: String,
    trip_id: String,
    client_instance_id: String,
    start_position: Coordinate,
) -> JoinHandle<()> {
    tokio::spawn(
        async move {
            /*
             * Configurazione della simulazione.
             *
             * Ogni tick rappresenta 30 secondi.
             *
             * Una pausa di almeno 6 tick permette
             * quindi al server di osservare circa
             * 3 minuti senza variazione di posizione.
             */
            let config =
                RandomWalkerConfig::new(
                    42,
                    start_position,
                    0.001,
                    0.20,
                    6,
                    10,
                );

            let mut walker =
                RandomWalker::new(
                    config
                );

            /*
             * Se un invio fallisce, conserviamo
             * la posizione non ancora consegnata
             * e ritentiamo quella stessa posizione.
             */
            let mut pending_position:
                Option<Coordinate> =
                None;

            loop {
                /*
                 * Generiamo una nuova posizione soltanto
                 * se non esiste già una posizione
                 * in attesa di essere inviata.
                 */
                let position =
                    match pending_position {
                        Some(position) =>
                            position,

                        None =>
                            walker.next_position(),
                    };

                /*
                 * Creiamo un client autenticato.
                 */
                let mut grpc_client =
                    match network
                        .authenticated_client(
                            &token
                        )
                    {
                        Ok(client) =>
                            client,

                        Err(error) => {
                            log::error!(
                                "Errore creazione client autenticato: {}",
                                error
                            );

                            break;
                        }
                    };

                /*
                 * Invio posizione al server.
                 */
                let response =
                    grpc_client
                        .send_position(
                            Request::new(
                                PositionUpdate {
                                    trip_id:
                                        trip_id.clone(),

                                    latitude:
                                        position.latitude,

                                    longitude:
                                        position.longitude,

                                    client_instance_id:
                                        client_instance_id.clone(),
                                }
                            )
                        )
                        .await;

                match response {
                    Ok(response) => {
                        let ack =
                            response.into_inner();

                        if !ack.success {
                            /*
                             * Se un'altra istanza possiede
                             * già il tracking, questa istanza
                             * non deve terminare.
                             *
                             * Riprova periodicamente così,
                             * dopo il timeout del watchdog,
                             * potrà acquisire la ownership.
                             */
                            if ack.message.contains(
                                "Tracking già gestito da un'altra istanza client"
                            ) {
                                log::info!(
                                    "Tracking del trip {} già gestito da un'altra istanza",
                                    trip_id
                                );

                                /*
                                 * L'istanza rimane in standby:
                                 * non può produrre coordinate,
                                 * ma recupera dal server lo stato
                                 * e l'ultima posizione autorevoli.
                                 */
                                let synchronization =
                                    grpc_client
                                        .get_active_trip(
                                            Request::new(
                                                GetActiveTripRequest {
                                                    client_instance_id:
                                                        client_instance_id.clone(),
                                                }
                                            )
                                        )
                                        .await;

                                match synchronization {
                                    Ok(response) => {
                                        let synchronized =
                                            response.into_inner();

                                        if synchronized.active
                                            && synchronized.trip_id
                                                == trip_id
                                        {
                                            let synchronized_status =
                                                if synchronized.status
                                                    .is_empty()
                                                {
                                                    "DISCONNECTED"
                                                        .to_string()
                                                } else {
                                                    synchronized.status
                                                };

                                            let synchronized_position =
                                                if synchronized.has_position
                                                {
                                                    Coordinate::new(
                                                        synchronized.latitude,
                                                        synchronized.longitude,
                                                    )
                                                } else {
                                                    let state =
                                                        client_state
                                                            .lock()
                                                            .await;

                                                    state.current_position
                                                };

                                            {
                                                let mut state =
                                                    client_state
                                                        .lock()
                                                        .await;

                                                if synchronized.has_position
                                                {
                                                    state.update_position(
                                                        synchronized_position
                                                    );
                                                }

                                                state.update_status(
                                                    synchronized_status.clone()
                                                );
                                            }

                                            let update =
                                                TrackingUpdate {
                                                    trip_id:
                                                        trip_id.clone(),

                                                    status:
                                                        synchronized_status,

                                                    position:
                                                        synchronized_position,
                                                };

                                            if let Err(error) =
                                                app.emit(
                                                    "tracking-update",
                                                    update,
                                                )
                                            {
                                                log::error!(
                                                    "Errore emissione evento di sincronizzazione tracking: {}",
                                                    error
                                                );
                                            }
                                        }
                                    }

                                    Err(error) => {
                                        log::error!(
                                            "Errore durante la sincronizzazione del tracking in standby: {}",
                                            error
                                        );
                                    }
                                }

                                pending_position =
                                    Some(position);

                                tokio::time::sleep(
                                    Duration::from_secs(
                                        RETRY_INTERVAL_SECS
                                    )
                                )
                                .await;

                                continue;
                            }

                            log::error!(
                                "Posizione rifiutata dal server: {}",
                                ack.message
                            );

                            /*
                             * Se il server rifiuta la posizione
                             * perché, dopo un riavvio, non conosce
                             * più il trip nello stato runtime,
                             * proviamo a recuperarlo da PostgreSQL
                             * tramite GetActiveTrip.
                             */
                            if ack.message.contains(
                                "L'utente non ha un trip attivo"
                            ) {
                                log::info!(
                                    "Tentativo di recovery del trip {}",
                                    trip_id
                                );

                                let recovery =
                                    grpc_client
                                        .get_active_trip(
                                            Request::new(
                                                GetActiveTripRequest {
                                                    client_instance_id:
                                                        client_instance_id.clone(),
                                                }
                                            )
                                        )
                                        .await;

                                match recovery {
                                    Ok(response) => {
                                        let recovered =
                                            response.into_inner();

                                        /*
                                         * Il server ha recuperato
                                         * proprio il trip che il client
                                         * stava già utilizzando.
                                         */
                                        if recovered.active
                                            && recovered.trip_id
                                                == trip_id
                                        {
                                            log::info!(
                                                "Trip {} recuperato correttamente",
                                                trip_id
                                            );

                                            /*
                                             * Conserviamo la posizione
                                             * corrente e la ritenteremo
                                             * dopo 5 secondi.
                                             */
                                            pending_position =
                                                Some(position);

                                            tokio::time::sleep(
                                                Duration::from_secs(
                                                    RETRY_INTERVAL_SECS
                                                )
                                            )
                                            .await;

                                            continue;
                                        }

                                        /*
                                         * Il database non contiene
                                         * più il trip che il client
                                         * stava utilizzando.
                                         */
                                        log::error!(
                                            "Impossibile recuperare il trip {}",
                                            trip_id
                                        );

                                        break;
                                    }

                                    Err(error) => {
                                        /*
                                         * La recovery può fallire
                                         * temporaneamente se il server
                                         * non è ancora completamente
                                         * disponibile.
                                         *
                                         * Manteniamo quindi la posizione
                                         * pendente e riproviamo.
                                         */
                                        log::error!(
                                            "Errore durante il recovery del trip: {}",
                                            error
                                        );

                                        pending_position =
                                            Some(position);

                                        tokio::time::sleep(
                                            Duration::from_secs(
                                                RETRY_INTERVAL_SECS
                                            )
                                        )
                                        .await;

                                        continue;
                                    }
                                }
                            }

                            /*
                             * Se il server rifiuta la posizione
                             * per un motivo diverso dalla perdita
                             * dello stato runtime o dall'ownership,
                             * interrompiamo il tracking.
                             */
                            break;
                        }

                        /*
                         * L'invio è riuscito.
                         * Non abbiamo più una posizione
                         * in attesa di consegna.
                         */
                        pending_position =
                            None;

                        let status =
                            status_from_server_message(
                                &ack.message
                            )
                            .unwrap_or_else(|| {
                                "UNKNOWN".to_string()
                            });

                        /*
                         * Aggiorniamo lo stato locale.
                         */
                        {
                            let mut state =
                                client_state
                                    .lock()
                                    .await;

                            state.update_position(
                                position
                            );

                            state.update_status(
                                status.clone()
                            );
                        }

                        /*
                         * Informiamo React.
                         */
                        let update =
                            TrackingUpdate {
                                trip_id:
                                    trip_id.clone(),

                                status,

                                position,
                            };

                        if let Err(error) =
                            app.emit(
                                "tracking-update",
                                update,
                            )
                        {
                            log::error!(
                                "Errore emissione evento tracking: {}",
                                error
                            );
                        }

                        /*
                         * Dopo un invio riuscito
                         * rispettiamo l'intervallo normale
                         * di 30 secondi.
                         */
                        tokio::time::sleep(
                            Duration::from_secs(
                                TRACKING_INTERVAL_SECS
                            )
                        )
                        .await;
                    }

                    Err(error) => {
                        log::error!(
                            "Errore durante SendPosition: {}",
                            error
                        );

                        /*
                         * Conserviamo la posizione corrente
                         * per ritentare esattamente lo stesso
                         * aggiornamento al prossimo tentativo.
                         */
                        pending_position =
                            Some(position);

                        /*
                         * Il viaggio rimane attivo,
                         * ma il client passa a DISCONNECTED.
                         *
                         * Manteniamo l'ultima posizione
                         * effettivamente confermata dal server.
                         */
                        let last_position = {
                            let mut state =
                                client_state
                                    .lock()
                                    .await;

                            state.update_status(
                                "DISCONNECTED".to_string()
                            );

                            state.current_position
                        };

                        /*
                         * Informiamo React.
                         */
                        let update =
                            TrackingUpdate {
                                trip_id:
                                    trip_id.clone(),

                                status:
                                    "DISCONNECTED".to_string(),

                                position:
                                    last_position,
                            };

                        if let Err(emit_error) =
                            app.emit(
                                "tracking-update",
                                update,
                            )
                        {
                            log::error!(
                                "Errore emissione evento DISCONNECTED: {}",
                                emit_error
                            );
                        }

                        /*
                         * Il task non termina.
                         * Attendiamo 5 secondi e poi
                         * ritentiamo la stessa posizione.
                         */
                        tokio::time::sleep(
                            Duration::from_secs(
                                RETRY_INTERVAL_SECS
                            )
                        )
                        .await;
                    }
                }
            }
        }
    )
}