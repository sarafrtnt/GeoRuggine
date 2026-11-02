
use proto::georuggine::{
    EndTripRequest, GetActiveTripRequest, StartTripRequest,
};

use serde::Serialize;
use tauri::{AppHandle, State};
use tonic::Request;

use crate::commands::tracking::spawn_tracking_task;
use crate::commands::trip_history::start_automatic_trip_history_sync;
use crate::state::{AppState, Coordinate};

#[derive(Debug, Serialize)]
pub struct StartTripResult {
    pub success: bool,
    pub message: String,
    pub trip_id: String,
}

#[derive(Debug, Serialize)]
pub struct EndTripResult {
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct RecoverTripResult {
    pub active: bool,
    pub trip_id: String,
}

// ====================================================
// START TRIP
// ====================================================

#[tauri::command]
pub async fn start_trip(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartTripResult, String> {
    /*
     * Recuperiamo le credenziali della sessione.
     * Non manteniamo alcun lock durante la RPC.
     */
    let (token, username) = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let username = client_state
            .username
            .clone()
            .ok_or_else(|| "Username utente non disponibile".to_string())?;

        (token, username)
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    /*
     * La richiesta può rimanere in attesa.
     * Durante questa attesa potrebbe avvenire
     * un logout oppure un nuovo login.
     */
    let response = client
        .start_trip(Request::new(StartTripRequest {}))
        .await
        .map_err(|error| {
            format!(
                "Errore durante l'avvio del viaggio: {}",
                error.message()
            )
        })?
        .into_inner();

    /*
     * Proteggiamo l'intera applicazione locale
     * della risposta.
     */
    let _session_guard = state.session_transition.lock().await;

    /*
     * La risposta appartiene al JWT utilizzato
     * per inviare StartTrip.
     *
     * Se il JWT corrente è diverso, non
     * modifichiamo stato, cache o tracking.
     */
    {
        let client_state = state.client.lock().await;

        if client_state.token.as_deref() != Some(token.as_str()) {
            return Err(
                "La sessione è cambiata durante l'avvio del viaggio".to_string()
            );
        }
    }

    /*
     * Manteniamo il comportamento originale:
     * il server può restituire un trip_id
     * anche se il viaggio era già attivo.
     */
    if !response.trip_id.is_empty() {
        /*
         * Aggiorniamo la cache Sled solo dopo
         * aver verificato la sessione.
         */
        {
            let database = state.database.lock().await;

            let database = database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato".to_string()
                })?;

            database.save_current_trip(
                &username,
                &response.trip_id,
                "DISCONNECTED",
            )?;
        }

        /*
         * Aggiorniamo lo stato locale.
         */
        let start_position = {
            let mut client_state = state.client.lock().await;

            client_state.start_trip(response.trip_id.clone());

            client_state.current_position
        };

        /*
         * Sostituiamo il task precedente
         * mentre la transizione è protetta.
         *
         * Un logout non può interrompere
         * questa operazione a metà.
         */
        {
            let mut tracking_task =
                state.tracking_task.lock().await;

            if let Some(task) = tracking_task.take() {
                task.abort();
            }

            let task = spawn_tracking_task(
                app.clone(),
                state.client.clone(),
                network.clone(),
                token.clone(),
                response.trip_id.clone(),
                state.client_instance_id.clone(),
                start_position,
            );

            *tracking_task = Some(task);
        }
    }

    Ok(StartTripResult {
        success: response.success,
        message: response.message,
        trip_id: response.trip_id,
    })
}

// ====================================================
// RECOVER TRIP
// ====================================================

#[tauri::command]
pub async fn recover_trip(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<RecoverTripResult, String> {
    /*
     * La recovery viene eseguita dopo
     * il login oppure al ripristino
     * della sessione.
     */
    let (token, username) = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let username = client_state
            .username
            .clone()
            .ok_or_else(|| "Username utente non disponibile".to_string())?;

        (token, username)
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let client_instance_id = state.client_instance_id.clone();

    /*
     * Il server è la fonte autorevole
     * sull'esistenza di un viaggio attivo.
     */
    let response = client
        .get_active_trip(Request::new(GetActiveTripRequest {
            client_instance_id: client_instance_id.clone(),
        }))
        .await
        .map_err(|error| {
            format!(
                "Errore durante il recupero del viaggio: {}",
                error.message()
            )
        })?
        .into_inner();

    /*
     * Nessun lock è rimasto acquisito
     * durante la comunicazione gRPC.
     */
    let _session_guard = state.session_transition.lock().await;

    /*
     * Prima di applicare la risposta,
     * controlliamo che appartenga ancora
     * alla sessione autenticata.
     */
    {
        let client_state = state.client.lock().await;

        if client_state.token.as_deref() != Some(token.as_str()) {
            return Err(
                "La sessione è cambiata durante il recupero del viaggio".to_string()
            );
        }
    }

    /*
     * CASO 1:
     * nessun viaggio attivo sul server.
     */
    if !response.active || response.trip_id.is_empty() {
        /*
         * La cache locale viene riallineata
         * allo stato autorevole del server.
         */
        {
            let database = state.database.lock().await;

            let database = database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato".to_string()
                })?;

            database.clear_current_trip(&username)?;
        }

        /*
         * Interrompiamo un eventuale
         * tracking precedente.
         */
        {
            let mut tracking_task =
                state.tracking_task.lock().await;

            if let Some(task) = tracking_task.take() {
                task.abort();
            }
        }

        {
            let mut client_state = state.client.lock().await;

            client_state.end_trip();
        }

        return Ok(RecoverTripResult {
            active: false,
            trip_id: String::new(),
        });
    }

    /*
     * CASO 2:
     * il server ha trovato un viaggio aperto.
     */

    let cached_status = if response.status.is_empty() {
        "DISCONNECTED"
    } else {
        response.status.as_str()
    };

    /*
     * Riallineiamo la cache.
     *
     * save_current_trip conserva le posizioni
     * se l'identificativo è invariato e
     * inizializza una nuova cache altrimenti.
     */
    {
        let database = state.database.lock().await;

        let database = database
            .as_ref()
            .ok_or_else(|| {
                "Database locale non inizializzato".to_string()
            })?;

        database.save_current_trip(
            &username,
            &response.trip_id,
            cached_status,
        )?;
    }

    /*
     * Ripristiniamo:
     * - identificativo del viaggio;
     * - stato restituito dal server;
     * - ultima posizione confermata.
     */
    let start_position = {
        let mut client_state = state.client.lock().await;

        client_state.start_trip(response.trip_id.clone());

        if !response.status.is_empty() {
            client_state.update_status(response.status.clone());
        }

        if response.has_position {
            client_state.update_position(Coordinate::new(
                response.latitude,
                response.longitude,
            ));
        }

        client_state.current_position
    };

    /*
     * Sostituiamo il tracking precedente.
     *
     * Non riutilizziamo un task con un JWT
     * eventualmente appartenente a una
     * sessione precedente.
     */
    {
        let mut tracking_task =
            state.tracking_task.lock().await;

        if let Some(task) = tracking_task.take() {
            task.abort();
        }

        let task = spawn_tracking_task(
            app.clone(),
            state.client.clone(),
            network.clone(),
            token.clone(),
            response.trip_id.clone(),
            client_instance_id,
            start_position,
        );

        *tracking_task = Some(task);
    }

    Ok(RecoverTripResult {
        active: true,
        trip_id: response.trip_id,
    })
}

// ====================================================
// END TRIP
// ====================================================

#[tauri::command]
pub async fn end_trip(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<EndTripResult, String> {
    /*
     * Recuperiamo la sessione e il viaggio
     * da terminare.
     */
    let (token, username, trip_id) = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let username = client_state
            .username
            .clone()
            .ok_or_else(|| "Username utente non disponibile".to_string())?;

        let trip_id = client_state
            .current_trip_id
            .clone()
            .ok_or_else(|| "Nessun viaggio attivo".to_string())?;

        (token, username, trip_id)
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    /*
     * Interrompiamo il tracking prima
     * di inviare EndTrip, come avveniva
     * nel codice originale.
     *
     * La verifica della sessione e
     * l'arresto del task sono coordinati.
     */
    {
        let _session_guard =
            state.session_transition.lock().await;

        let session_matches = {
            let client_state = state.client.lock().await;

            client_state.token.as_deref() == Some(token.as_str())
                && client_state.current_trip_id.as_deref()
                    == Some(trip_id.as_str())
        };

        if !session_matches {
            return Err(
                "La sessione o il viaggio sono cambiati prima della chiusura"
                    .to_string()
            );
        }

        let mut tracking_task =
            state.tracking_task.lock().await;

        if let Some(task) = tracking_task.take() {
            task.abort();
        }
    }

    /*
     * EndTrip viene eseguito SENZA
     * mantenere session_transition.
     */
    let mut client = network.authenticated_client(&token)?;

    let response = client
        .end_trip(Request::new(EndTripRequest {
            trip_id: trip_id.clone(),
        }))
        .await
        .map_err(|error| {
            format!(
                "Errore durante la chiusura del viaggio: {}",
                error.message()
            )
        })?
        .into_inner();

    /*
     * Se il server conferma la chiusura,
     * ripuliamo stato e cache locale.
     */
    if response.success {
        let _session_guard =
            state.session_transition.lock().await;

        /*
         * Verifichiamo sia il JWT sia
         * l'identificativo del viaggio.
         *
         * Una risposta precedente non deve
         * cancellare una sessione nuova
         * oppure un viaggio differente.
         */
        let session_matches = {
            let client_state = state.client.lock().await;

            client_state.token.as_deref() == Some(token.as_str())
                && client_state.current_trip_id.as_deref()
                    == Some(trip_id.as_str())
        };

        if !session_matches {
            return Err(
                "Il viaggio è stato chiuso sul server, ma la sessione locale è cambiata"
                    .to_string()
            );
        }

        /*
         * Eliminiamo la cache del viaggio
         * relativo all'utente corrente.
         */
        {
            let database = state.database.lock().await;

            let database = database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato".to_string()
                })?;

            database.clear_current_trip(&username)?;
        }

        {
            let mut client_state = state.client.lock().await;

            client_state.end_trip();
        }

        // Il nuovo viaggio concluso diventa disponibile nella cache offline
        // senza richiedere di aprire manualmente la sezione Viaggi.
        start_automatic_trip_history_sync(app, username, token);
    }

    Ok(EndTripResult {
        success: response.success,
        message: response.message,
    })
}
