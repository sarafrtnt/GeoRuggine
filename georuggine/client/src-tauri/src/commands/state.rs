use std::{
    sync::Arc,
    time::Duration,
};

use serde::Serialize;

use tauri::{
    AppHandle,
    Emitter,
    State,
};

use tokio::sync::Mutex;

use crate::{
    commands::message::spawn_message_task,

    database::connection::{
        CachedCurrentTrip,
        LocalDatabase,
   },

    network::client::NetworkClient,

    state::{
        AppState,
        Coordinate,
    },
};


const CONNECTION_CHECK_INTERVAL_SECS: u64 = 5;


#[derive(Debug, Serialize)]
pub struct ClientStateResult {
    pub current_trip_id:
        Option<String>,

    pub status:
        String,

    pub current_position:
        Coordinate,
}


#[tauri::command]
pub async fn get_client_state(
    state: State<'_, AppState>,
) -> Result<ClientStateResult, String> {

    let client_state =
        state.client.lock().await;


    Ok(
        ClientStateResult {
            current_trip_id:
                client_state
                    .current_trip_id
                    .clone(),

            status:
                client_state
                    .status
                    .clone(),

            current_position:
                client_state
                    .current_position,
        }
    )
}

/*
 * Restituisce il viaggio corrente salvato
 * nella cache locale Sled.
 *
 * Non effettua alcuna richiesta al server.
 * Può quindi essere utilizzata anche quando
 * l'applicazione è completamente offline.
 *
 * La cache contiene:
 * - trip_id;
 * - ultimo stato noto;
 * - ultima posizione confermata;
 * - fino a 300 posizioni confermate.
 */
#[tauri::command]
pub async fn get_cached_current_trip(
    state: State<'_, AppState>,
) -> Result<Option<CachedCurrentTrip>, String> {

    let (
        username,
        role,
    ) = {

        let client_state =
            state.client
                .lock()
                .await;


        let username =
            client_state
                .username
                .clone()
                .ok_or_else(|| {
                    "Utente non autenticato"
                        .to_string()
                })?;


        let role =
            client_state
                .role
                .clone()
                .ok_or_else(|| {
                    "Ruolo utente non disponibile"
                        .to_string()
                })?;


        (
            username,
            role,
        )
    };


    /*
     * La cache del viaggio corrente
     * riguarda soltanto i DRIVER.
     */
    if !role.eq_ignore_ascii_case(
        "DRIVER"
    ) {
        return Ok(None);
    }


    let database =
        state.database
            .lock()
            .await;


    let database =
        database
            .as_ref()
            .ok_or_else(|| {
                "Database locale non inizializzato"
                    .to_string()
            })?;


    database.load_current_trip(
        &username
    )
}

#[tauri::command]
pub async fn get_server_connection_state(
    state: State<'_, AppState>,
) -> Result<bool, String> {

    let connected =
        state.server_connected
            .lock()
            .await;


    Ok(*connected)
}


#[derive(Debug, Serialize)]
pub struct SessionResult {
    pub authenticated:
        bool,

    pub username:
        Option<String>,

    pub role:
        Option<String>,
}


/*
 * Aggiorna lo stato globale della connessione.
 *
 * L'evento Tauri viene emesso SOLTANTO
 * se il valore cambia realmente.
 *
 * In questo modo evitiamo:
 *
 * ONLINE -> ONLINE   evento inutile
 * OFFLINE -> OFFLINE evento inutile
 *
 * e notifichiamo React soltanto per:
 *
 * ONLINE -> OFFLINE
 * OFFLINE -> ONLINE
 */
pub(crate) async fn set_server_connection_state(
    app: &AppHandle,
    connection_state: &Arc<Mutex<bool>>,
    connected: bool,
) -> bool {

    let changed = {
        let mut current =
            connection_state
                .lock()
                .await;


        if *current == connected {
            false
        } else {
            *current =
                connected;

            true
        }
    };


    if changed {

        if let Err(error) =
            app.emit(
                "server-connection-changed",
                connected,
            )
        {
            log::error!(
                "Errore emissione stato connessione server: {}",
                error
            );
        }


        if connected {
            log::info!(
                "Stato connessione: ONLINE"
            );
        } else {
            log::warn!(
                "Stato connessione: OFFLINE"
            );
        }
    }


    changed
}


/*
 * Avvia il monitor permanente della
 * disponibilità del server.
 *
 * Questo task:
 *
 * - rimane attivo per tutta la sessione;
 * - controlla il server ogni 5 secondi;
 * - emette eventi soltanto sui cambi reali;
 * - aggiorna NetworkClient quando il server
 *   torna disponibile;
 * - riavvia la subscription dei messaggi
 *   dopo una riconnessione.
 */
pub(crate) async fn ensure_connection_monitor(
    app: AppHandle,
    state: &State<'_, AppState>,
    token: String,
    role: String,
    username: String,
    database: LocalDatabase,
) {

    let mut monitor_task =
        state.reconnect_task
            .lock()
            .await;


    /*
     * Se il monitor esiste già ed è ancora
     * attivo non ne creiamo un secondo.
     */
    let should_start =
        monitor_task
            .as_ref()
            .map(
                |task| {
                    task.is_finished()
                }
            )
            .unwrap_or(true);


    if !should_start {
        return;
    }


    if let Some(task) =
        monitor_task.take()
    {
        task.abort();
    }


    let client_state =
        state.client.clone();

    let network_state =
        state.network.clone();

    let connection_state =
        state.server_connected.clone();

    let message_task =
        state.message_task.clone();


    let task =
        tokio::spawn(
            async move {

                loop {

                    tokio::time::sleep(
                        Duration::from_secs(
                            CONNECTION_CHECK_INTERVAL_SECS
                        )
                    )
                    .await;


                    /*
                     * Il monitor appartiene alla
                     * sessione che lo ha creato.
                     *
                     * Se nel frattempo è stato fatto
                     * logout oppure è cambiato token,
                     * il task deve terminare.
                     */
                    let session_still_valid = {

                        let current_state =
                            client_state
                                .lock()
                                .await;


                        current_state
                            .is_authenticated()
                            && current_state
                                .token
                                .as_deref()
                                == Some(
                                    token.as_str()
                                )
                    };


                    if !session_still_valid {

                        log::info!(
                            "Sessione terminata: arresto monitor connessione"
                        );


                        break;
                    }


                    /*
                     * Usiamo una nuova connessione
                     * per verificare realmente che
                     * il server sia raggiungibile.
                     */
                    match NetworkClient::connect_default()
                        .await
                    {
                        Ok(network) => {

                            let currently_connected = {
                                let connected =
                                    connection_state
                                        .lock()
                                        .await;

                                *connected
                            };


                            /*
                             * Se eravamo offline e siamo
                             * tornati online, aggiorniamo
                             * prima NetworkClient.
                             *
                             * Così quando React riceve
                             * l'evento TRUE può già eseguire
                             * nuove RPC.
                             */
                            if !currently_connected {

                                {
                                    let mut stored_network =
                                        network_state
                                            .lock()
                                            .await;


                                    *stored_network =
                                        Some(
                                            network.clone()
                                        );
                                }


                                set_server_connection_state(
                                    &app,
                                    &connection_state,
                                    true,
                                )
                                .await;


                                /*
                                 * Lo stream messaggi potrebbe
                                 * essere ancora legato alla
                                 * vecchia connessione.
                                 *
                                 * Lo riavviamo una sola volta
                                 * al passaggio OFFLINE -> ONLINE.
                                 */
                                {
                                    let mut current_message_task =
                                        message_task
                                            .lock()
                                            .await;


                                    if let Some(task) =
                                        current_message_task
                                            .take()
                                    {
                                        task.abort();
                                    }


                                    let task =
                                        spawn_message_task(
                                            app.clone(),
                                            network,
                                            token.clone(),
                                            role.clone(),
                                            username.clone(),
                                            database.clone(),
                                        );


                                    *current_message_task =
                                        Some(task);
                                }
                            }
                        }


                        Err(error) => {

                            let currently_connected = {
                                let connected =
                                    connection_state
                                        .lock()
                                        .await;

                                *connected
                            };


                            /*
                             * Emettiamo OFFLINE soltanto
                             * al primo fallimento dopo uno
                             * stato ONLINE.
                             */
                            if currently_connected {

                                /*
                                 * Impedisce alle nuove command
                                 * Tauri di utilizzare una connessione
                                 * che sappiamo non essere disponibile.
                                 *
                                 * I task tracking/messaging già attivi
                                 * possiedono comunque il loro clone e
                                 * mantengono i propri retry interni.
                                 */
                                {
                                    let mut stored_network =
                                        network_state
                                            .lock()
                                            .await;


                                    *stored_network =
                                        None;
                                }


                                set_server_connection_state(
                                    &app,
                                    &connection_state,
                                    false,
                                )
                                .await;
                            }


                            log::debug!(
                                "Controllo connessione fallito: {}",
                                error
                            );
                        }
                    }
                }
            }
        );


    *monitor_task =
        Some(task);
}


#[tauri::command]
pub async fn get_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionResult, String> {

    let needs_restore = {

        let client_state =
            state.client
                .lock()
                .await;


        !client_state
            .is_authenticated()
    };


    /*
     * Se non esiste ancora una sessione
     * in memoria, proviamo a ripristinarla
     * dal database locale Sled.
     */
    if needs_restore {

        let stored_session = {

            let database =
                state.database
                    .lock()
                    .await;


            let database =
                database
                    .as_ref()
                    .ok_or_else(|| {
                        "Database locale non inizializzato"
                            .to_string()
                    })?;


            database.load_session()?
        };


        if let Some(stored_session) =
            stored_session
        {
            let role =
                stored_session
                    .role
                    .to_uppercase();


            if role != "DRIVER"
                && role != "ADMIN"
            {
                return Err(
                    "Ruolo salvato localmente non valido"
                        .to_string()
                );
            }


            let username =
                stored_session
                    .username;


            let token =
                stored_session
                    .token;


            {
                let mut client_state =
                    state.client
                        .lock()
                        .await;


                client_state.set_session(
                    username.clone(),
                    token,
                    role.clone(),
                );
            }


            /*
             * Se la sessione appartiene a un DRIVER,
             * proviamo a ripristinare anche il viaggio
             * corrente dalla cache locale Sled.
             *
             * Questo recupero non contatta il server:
             * serve quindi anche quando l'app viene
             * riaperta completamente offline.
             *
             * In memoria impostiamo comunque lo stato
             * a DISCONNECTED, perché il valore cached
             * descrive l'ultimo stato confermato dal
             * server ma non la connettività attuale.
             */
            if role == "DRIVER" {

                let cached_trip = {

                    let database =
                        state.database
                            .lock()
                            .await;


                    let database =
                        database
                            .as_ref()
                            .ok_or_else(|| {
                                "Database locale non inizializzato"
                                    .to_string()
                            })?;


                    database.load_current_trip(
                        &username
                    )
                };


                match cached_trip {

                    Ok(Some(cached_trip)) => {

                        let mut client_state =
                            state.client
                                .lock()
                                .await;


                        client_state.start_trip(
                            cached_trip.trip_id
                        );


                        client_state.update_status(
                            "DISCONNECTED"
                                .to_string()
                        );


                        if let Some(last_position) =
                            cached_trip.last_position
                        {
                            client_state.update_position(
                                Coordinate::new(
                                    last_position.latitude,
                                    last_position.longitude,
                                )
                            );
                        }
                    }


                    Ok(None) => {}


                    Err(error) => {

                        /*
                         * Una cache locale corrotta non deve
                         * impedire il ripristino della sessione.
                         * Il server rimane la fonte autorevole
                         * appena tornerà raggiungibile.
                         */
                        log::warn!(
                            "Impossibile ripristinare il viaggio dalla cache locale: {}",
                            error
                        );
                    }
                }
            }
        }
    }


    let (
        authenticated,
        username,
        role,
        token,
    ) = {

        let client_state =
            state.client
                .lock()
                .await;


        (
            client_state
                .is_authenticated(),

            client_state
                .username
                .clone(),

            client_state
                .role
                .clone(),

            client_state
                .token
                .clone(),
        )
    };


    if authenticated {

        let token_value =
            token
                .clone()
                .ok_or_else(|| {
                    "Token della sessione locale mancante"
                        .to_string()
                })?;


        let role_value =
            role
                .clone()
                .ok_or_else(|| {
                    "Ruolo della sessione locale mancante"
                        .to_string()
                })?;


        let username_value =
            username
                .clone()
                .ok_or_else(|| {
                    "Username della sessione locale mancante"
                        .to_string()
                })?;


        let database = {

            let database =
                state.database
                    .lock()
                    .await;


            database
                .as_ref()
                .cloned()
                .ok_or_else(|| {
                    "Database locale non inizializzato"
                        .to_string()
                })?
        };


        /*
         * Primo controllo immediato.
         *
         * Non aspettiamo i 5 secondi del monitor:
         * appena la sessione viene ripristinata
         * proviamo subito a raggiungere il server.
         */
        match NetworkClient::connect_default()
            .await
        {
            Ok(network) => {

                {
                    let mut stored_network =
                        state.network
                            .lock()
                            .await;


                    *stored_network =
                        Some(
                            network.clone()
                        );
                }


                set_server_connection_state(
                    &app,
                    &state.server_connected,
                    true,
                )
                .await;


                /*
                 * Garantisce che esista il task
                 * di ricezione messaggi.
                 */
                let mut message_task =
                    state.message_task
                        .lock()
                        .await;


                let should_start =
                    message_task
                        .as_ref()
                        .map(
                            |task| {
                                task.is_finished()
                            }
                        )
                        .unwrap_or(true);


                if should_start {

                    if let Some(task) =
                        message_task.take()
                    {
                        task.abort();
                    }


                    let task =
                        spawn_message_task(
                            app.clone(),
                            network,
                            token_value.clone(),
                            role_value.clone(),
                            username_value.clone(),
                            database.clone(),
                        );


                    *message_task =
                        Some(task);
                }
            }


            Err(error) => {

                {
                    let mut stored_network =
                        state.network
                            .lock()
                            .await;


                    *stored_network =
                        None;
                }


                set_server_connection_state(
                    &app,
                    &state.server_connected,
                    false,
                )
                .await;


                log::warn!(
                    "Server non raggiungibile durante il ripristino della sessione: {}. Continuo in modalità locale.",
                    error
                );
            }
        }


        /*
         * Il monitor viene avviato SEMPRE,
         * sia se il server è online sia se è offline.
         *
         * Questa è la differenza fondamentale
         * rispetto alla versione precedente.
         */
        ensure_connection_monitor(
            app.clone(),
            &state,
            token_value,
            role_value,
            username_value,
            database,
        )
        .await;
    }


    Ok(
        SessionResult {
            authenticated,
            username,
            role,
        }
    )
}