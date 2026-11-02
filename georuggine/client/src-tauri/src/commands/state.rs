
use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::{
    commands::{
        message::spawn_message_task,
        trip_history::start_automatic_trip_history_sync,
    },
    database::connection::{CachedCurrentTrip, LocalDatabase},
    network::client::NetworkClient,
    state::{AppState, ClientState, Coordinate},
};

const CONNECTION_CHECK_INTERVAL_SECS: u64 = 5;

#[derive(Debug, Serialize)]
pub struct ClientStateResult {
    pub current_trip_id: Option<String>,
    pub status: String,
    pub current_position: Coordinate,
}

#[tauri::command]
pub async fn get_client_state(
    state: State<'_, AppState>,
) -> Result<ClientStateResult, String> {
    let client_state = state.client.lock().await;

    Ok(ClientStateResult {
        current_trip_id: client_state.current_trip_id.clone(),
        status: client_state.status.clone(),
        current_position: client_state.current_position,
    })
}

// Recupera il viaggio corrente dalla cache Sled.
// Non richiede una connessione al server.
#[tauri::command]
pub async fn get_cached_current_trip(
    state: State<'_, AppState>,
) -> Result<Option<CachedCurrentTrip>, String> {
    let (username, role) = {
        let client_state = state.client.lock().await;

        let username = client_state
            .username
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .clone()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        (username, role)
    };

    if !role.eq_ignore_ascii_case("DRIVER") {
        return Ok(None);
    }

    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| "Database locale non inizializzato".to_string())?;

    database.load_current_trip(&username)
}

#[tauri::command]
pub async fn get_server_connection_state(
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let connected = state.server_connected.lock().await;
    Ok(*connected)
}

#[derive(Debug, Serialize)]
pub struct SessionResult {
    pub authenticated: bool,
    pub username: Option<String>,
    pub role: Option<String>,
}

// ====================================================
// CONTROLLO SCADENZA JWT
// ====================================================

// Legge il campo exp del JWT.
// Non verifica la firma, che rimane responsabilità del server.
pub(crate) fn is_token_expired(token: &str) -> bool {
    let parts: Vec<&str> = token.split('.').collect();

    if parts.len() != 3 {
        return true;
    }

    let payload = match URL_SAFE_NO_PAD.decode(parts[1]) {
        Ok(payload) => payload,
        Err(_) => return true,
    };

    let claims: Value = match serde_json::from_slice(&payload) {
        Ok(claims) => claims,
        Err(_) => return true,
    };

    let expiration = match claims.get("exp").and_then(Value::as_u64) {
        Some(expiration) => expiration,
        None => return true,
    };

    let current_time = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(duration) => duration.as_secs(),
        Err(_) => return true,
    };

    expiration <= current_time
}

// ====================================================
// INVALIDAZIONE CENTRALIZZATA DELLA SESSIONE
// ====================================================

// Invalida soltanto la sessione associata al JWT rifiutato.
// Protegge l'intera transizione, compresi task e connessione.
pub(crate) async fn invalidate_expired_session(
    app: &AppHandle,
    client_state: &Arc<Mutex<ClientState>>,
    network_state: &Arc<Mutex<Option<NetworkClient>>>,
    connection_state: &Arc<Mutex<bool>>,
    tracking_task: &Arc<Mutex<Option<JoinHandle<()>>>>,
    message_task: &Arc<Mutex<Option<JoinHandle<()>>>>,
    stats_task: &Arc<Mutex<Option<JoinHandle<()>>>>,
    stats_subscription_id: &Arc<Mutex<Option<String>>>,
    database: &LocalDatabase,
    token_to_invalidate: &str,
    session_transition: &Arc<Mutex<()>>,
) -> Result<bool, String> {
    let _session_guard = session_transition.lock().await;

    // Ordine dei lock delle statistiche:
    // stats_subscription_id -> stats_task.
    let mut current_subscription_id =
        stats_subscription_id.lock().await;

    let mut current_stats_task = stats_task.lock().await;

    {
        let mut current = client_state.lock().await;

        // La sessione è già stata sostituita:
        // non dobbiamo toccare quella nuova.
        if current.token.as_deref() != Some(token_to_invalidate) {
            return Ok(false);
        }

        // Cancella solo la sessione persistita,
        // conservando le altre cache.
        database.clear_session()?;

        current.clear_session();
    }

    if let Some(task) = current_stats_task.take() {
        task.abort();
    }

    *current_subscription_id = None;

    drop(current_stats_task);
    drop(current_subscription_id);

    // Arresto del tracking della sessione invalidata.
    {
        let mut task = tracking_task.lock().await;

        if let Some(handle) = task.take() {
            handle.abort();
        }
    }

    // Arresto dello streaming dei messaggi.
    {
        let mut task = message_task.lock().await;

        if let Some(handle) = task.take() {
            handle.abort();
        }
    }

    // Rimozione della connessione condivisa.
    {
        let mut network = network_state.lock().await;
        *network = None;
    }

    set_server_connection_state(
        app,
        connection_state,
        false,
    )
    .await;

    if let Err(error) = app.emit(
        "session-expired",
        "La sessione è scaduta o non è più valida. Effettua nuovamente il login.",
    ) {
        log::error!(
            "Errore emissione evento session-expired: {}",
            error
        );
    }

    log::warn!(
        "Sessione invalidata: autenticazione scaduta o rifiutata"
    );

    Ok(true)
}

// ====================================================
// STATO CONNESSIONE SERVER
// ====================================================

pub(crate) async fn set_server_connection_state(
    app: &AppHandle,
    connection_state: &Arc<Mutex<bool>>,
    connected: bool,
) -> bool {
    let changed = {
        let mut current = connection_state.lock().await;

        if *current == connected {
            false
        } else {
            *current = connected;
            true
        }
    };

    if changed {
        if let Err(error) = app.emit(
            "server-connection-changed",
            connected,
        ) {
            log::error!(
                "Errore emissione stato connessione server: {}",
                error
            );
        }

        if connected {
            log::info!("Stato connessione: ONLINE");
        } else {
            log::warn!("Stato connessione: OFFLINE");
        }
    }

    changed
}

// ====================================================
// MONITOR CONNESSIONE E RICONNESSIONE
// ====================================================

// Un monitor appartiene a una singola sessione.
// Controlla il server e ripristina lo stream messaggi.
pub(crate) async fn ensure_connection_monitor(
    app: AppHandle,
    state: &State<'_, AppState>,
    token: String,
    role: String,
    username: String,
    database: LocalDatabase,
) {
    let mut monitor_task = state.reconnect_task.lock().await;

    let should_start = monitor_task
        .as_ref()
        .map(|task| task.is_finished())
        .unwrap_or(true);

    if !should_start {
        return;
    }

    if let Some(task) = monitor_task.take() {
        task.abort();
    }

    let session_transition = state.session_transition.clone();
    let client_state = state.client.clone();
    let network_state = state.network.clone();
    let connection_state = state.server_connected.clone();

    let tracking_task = state.tracking_task.clone();
    let message_task = state.message_task.clone();
    let stats_task = state.stats_task.clone();

    let stats_subscription_id =
        state.stats_subscription_id.clone();

    let task = tokio::spawn(async move {
        loop {
            // Il monitor termina se la sua sessione
            // non è più quella attiva.
            let session_still_valid = {
                let current = client_state.lock().await;

                current.is_authenticated()
                    && current.token.as_deref()
                        == Some(token.as_str())
            };

            if !session_still_valid {
                log::info!(
                    "Sessione sostituita: arresto monitor connessione"
                );
                break;
            }

            // Controlliamo la scadenza anche offline.
            if is_token_expired(&token) {
                if let Err(error) = invalidate_expired_session(
                    &app,
                    &client_state,
                    &network_state,
                    &connection_state,
                    &tracking_task,
                    &message_task,
                    &stats_task,
                    &stats_subscription_id,
                    &database,
                    &token,
                    &session_transition,
                )
                .await
                {
                    log::error!(
                        "Errore invalidazione sessione: {}",
                        error
                    );
                }

                break;
            }

            // Tentativo di connessione SENZA mantenere
            // bloccato il mutex delle sessioni.
            let connection_attempt =
                NetworkClient::connect_default().await;

            // Da questo momento la verifica e l'aggiornamento
            // della connessione sono una transizione protetta.
            let _session_guard =
                session_transition.lock().await;

            let session_still_valid = {
                let current = client_state.lock().await;

                current.token.as_deref()
                    == Some(token.as_str())
            };

            if !session_still_valid {
                break;
            }

            match connection_attempt {
                Ok(network) => {
                    let currently_connected = {
                        let connected = connection_state.lock().await;
                        *connected
                    };

                    if !currently_connected {
                        {
                            let mut stored_network =
                                network_state.lock().await;

                            *stored_network = Some(network.clone());
                        }

                        set_server_connection_state(
                            &app,
                            &connection_state,
                            true,
                        )
                        .await;

                        // Ripristino messaggistica dopo
                        // il passaggio OFFLINE -> ONLINE.
                        {
                            let mut current_message_task =
                                message_task.lock().await;

                            if let Some(task) =
                                current_message_task.take()
                            {
                                task.abort();
                            }

                            let task = spawn_message_task(
                                app.clone(),
                                network,
                                token.clone(),
                                role.clone(),
                                username.clone(),
                                database.clone(),
                            );

                            *current_message_task = Some(task);
                        }

                        // Riempie la cache anche se la pagina Viaggi non viene aperta.
                        // Il task verifica l'identità della sessione prima di salvare.
                        if role.eq_ignore_ascii_case("DRIVER") {
                            start_automatic_trip_history_sync(
                                app.clone(),
                                username.clone(),
                                token.clone(),
                            );
                        }
                    }
                }

                Err(error) => {
                    let currently_connected = {
                        let connected = connection_state.lock().await;
                        *connected
                    };

                    if currently_connected {
                        {
                            let mut stored_network =
                                network_state.lock().await;

                            *stored_network = None;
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

            // Il mutex va rilasciato prima di attendere.
            drop(_session_guard);

            tokio::time::sleep(
                Duration::from_secs(
                    CONNECTION_CHECK_INTERVAL_SECS
                )
            )
            .await;
        }
    });

    *monitor_task = Some(task);
}

// ====================================================
// RIPRISTINO SESSIONE DA SLED
// ====================================================

#[tauri::command]
pub async fn get_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionResult, String> {
    // Non ripristinare una sessione mentre
    // login, logout o invalidazione la modificano.
    let _session_guard = state.session_transition.lock().await;

    let needs_restore = {
        let client_state = state.client.lock().await;
        !client_state.is_authenticated()
    };

    if needs_restore {
        let stored_session = {
            let database = state.database.lock().await;

            let database = database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato".to_string()
                })?;

            database.load_session()?
        };

        if let Some(stored_session) = stored_session {
            let role = stored_session.role.to_uppercase();

            if role != "DRIVER" && role != "ADMIN" {
                return Err(
                    "Ruolo salvato localmente non valido".to_string()
                );
            }

            let username = stored_session.username;
            let token = stored_session.token;

            if is_token_expired(&token) {
                {
                    let database = state.database.lock().await;

                    let database = database
                        .as_ref()
                        .ok_or_else(|| {
                            "Database locale non inizializzato".to_string()
                        })?;

                    database.clear_session()?;
                }

                log::warn!(
                    "Sessione persistita scaduta: richiesto nuovo login"
                );

                if let Err(error) = app.emit(
                    "session-expired",
                    "La sessione è scaduta. Effettua nuovamente il login.",
                ) {
                    log::error!(
                        "Errore emissione session-expired: {}",
                        error
                    );
                }
            } else {
                {
                    let mut client_state =
                        state.client.lock().await;

                    client_state.set_session(
                        username.clone(),
                        token,
                        role.clone(),
                    );
                }

                // Ripristino del viaggio DRIVER
                // usando esclusivamente la cache Sled.
                if role == "DRIVER" {
                    let cached_trip = {
                        let database =
                            state.database.lock().await;

                        let database = database
                            .as_ref()
                            .ok_or_else(|| {
                                "Database locale non inizializzato".to_string()
                            })?;

                        database.load_current_trip(&username)
                    };

                    match cached_trip {
                        Ok(Some(cached_trip)) => {
                            let mut client_state =
                                state.client.lock().await;

                            client_state.start_trip(
                                cached_trip.trip_id
                            );

                            client_state.update_status(
                                "DISCONNECTED".to_string()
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
                            log::warn!(
                                "Impossibile ripristinare il viaggio dalla cache locale: {}",
                                error
                            );
                        }
                    }
                }
            }
        }
    }

    let (authenticated, username, role, token) = {
        let client_state = state.client.lock().await;

        (
            client_state.is_authenticated(),
            client_state.username.clone(),
            client_state.role.clone(),
            client_state.token.clone(),
        )
    };

    if authenticated {
        let token_value = token.ok_or_else(|| {
            "Token della sessione locale mancante".to_string()
        })?;

        let role_value = role
            .clone()
            .ok_or_else(|| {
                "Ruolo della sessione locale mancante".to_string()
            })?;

        let username_value = username
            .clone()
            .ok_or_else(|| {
                "Username della sessione locale mancante".to_string()
            })?;

        let database = {
            let database = state.database.lock().await;

            database
                .as_ref()
                .cloned()
                .ok_or_else(|| {
                    "Database locale non inizializzato".to_string()
                })?
        };

        // Il monitor gestisce la riconnessione
        // senza richiedere che il server sia online ora.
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

    Ok(SessionResult {
        authenticated,
        username,
        role,
    })
}
