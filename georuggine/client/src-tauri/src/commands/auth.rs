use proto::georuggine::{LoginRequest, RegisterRequest};

use serde::Serialize;
use tauri::{AppHandle, State};
use tonic::Request;

use crate::{
    commands::{
        message::spawn_message_task,
        trip_history::start_automatic_trip_history_sync,
        state::{ensure_connection_monitor, set_server_connection_state},
    },
    network::client::NetworkClient,
    state::AppState,
};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};

use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct RegisterResult {
    pub success: bool,
    pub message: String,
    pub user_id: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResult {
    pub token: String,
    pub username: String,
}

pub(crate) async fn get_network_client(
    state: &State<'_, AppState>,
) -> Result<NetworkClient, String> {
    let mut network = state.network.lock().await;

    if let Some(client) = network.as_ref() {
        return Ok(client.clone());
    }

    let client = NetworkClient::connect_default().await?;

    *network = Some(client.clone());

    Ok(client)
}

#[tauri::command]
pub async fn register(
    username: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<RegisterResult, String> {
    let network = get_network_client(&state).await?;

    let mut client = network.public_client();

    let request = RegisterRequest { username, password };

    let response = client
        .register(Request::new(request))
        .await
        .map_err(|error| format!("Errore durante la registrazione: {}", error.message()))?
        .into_inner();

    Ok(RegisterResult {
        success: response.success,
        message: response.message,
        user_id: response.user_id,
    })
}

// ====================================================
// SUPPORTO AUTENTICAZIONE
// ====================================================

/*
 * Estrae il ruolo dal payload del JWT
 * restituito dal server dopo il login.
 *
 * La firma e la validità del token vengono
 * verificate dal server quando il client
 * effettua le richieste autenticate.
 */
fn get_role_from_token(token: &str) -> Result<String, String> {
    let parts: Vec<&str> = token.split('.').collect();

    if parts.len() != 3 {
        return Err("Formato JWT non valido".to_string());
    }

    let payload = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| "Impossibile decodificare il JWT".to_string())?;

    let claims: Value =
        serde_json::from_slice(&payload).map_err(|_| "Payload JWT non valido".to_string())?;

    let role = claims
        .get("role")
        .and_then(Value::as_str)
        .ok_or_else(|| "Ruolo non presente nel JWT".to_string())?
        .to_uppercase();

    match role.as_str() {
        "DRIVER" | "ADMIN" => Ok(role),

        _ => Err("Ruolo utente non riconosciuto".to_string()),
    }
}

// ====================================================
// LOGIN
// ====================================================

#[tauri::command]
pub async fn login(
    username: String,
    password: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LoginResult, String> {
    let network = get_network_client(&state).await?;

    let mut client = network.public_client();

    let request = LoginRequest {
        username: username.clone(),
        password,
    };

    let response = client
        .login(Request::new(request))
        .await
        .map_err(|error| format!("Errore durante il login: {}", error.message()))?
        .into_inner();

    let token = response.token;

    if token.trim().is_empty() {
        return Err("Il server ha restituito un token vuoto".to_string());
    }

    let role = get_role_from_token(&token)?;

    // Il login remoto è concluso: serializziamo la sostituzione locale.
    let _session_guard = state.session_transition.lock().await;

    // Il tracking appartiene alla sessione precedente.
    {
        let mut tracking_task = state.tracking_task.lock().await;
        if let Some(task) = tracking_task.take() {
            task.abort();
        }
    }

    /*
     * Interrompiamo l'eventuale monitor
     * appartenente alla sessione precedente.
     */
    {
        let mut reconnect_task = state.reconnect_task.lock().await;

        if let Some(task) = reconnect_task.take() {
            task.abort();
        }
    }

    /*
     * ------------------------------------------------
     * RESET SOTTOSCRIZIONE STATISTICHE
     * ------------------------------------------------
     *
     * Il nuovo login rende obsolete le
     * sottoscrizioni della sessione precedente.
     *
     * Blocchiamo prima stats_subscription_id
     * e poi stats_task.
     *
     * È lo stesso ordine utilizzato da
     * start_stats_subscription() e
     * stop_stats_subscription().
     *
     * In questo modo il reset è coordinato
     * con le operazioni sulle sottoscrizioni.
     */
    {
        let mut current_subscription_id = state.stats_subscription_id.lock().await;

        let mut stats_task = state.stats_task.lock().await;

        if let Some(task) = stats_task.take() {
            task.abort();
        }

        *current_subscription_id = None;
    }

    /*
     * Il login è appena riuscito:
     * il server è raggiungibile.
     */
    set_server_connection_state(&app, &state.server_connected, true).await;

    /*
     * Persistenza locale della sessione.
     */
    {
        let database = state.database.lock().await;

        let database = database
            .as_ref()
            .ok_or_else(|| "Database locale non inizializzato".to_string())?;

        database.save_session(&username, &token, &role)?;
    }

    /*
     * Aggiornamento della sessione in memoria.
     */
    {
        let mut client_state = state.client.lock().await;

        // Evita di conservare il viaggio e lo stato della sessione precedente.
        client_state.clear_session();
        client_state.set_session(username.clone(), token.clone(), role.clone());
    }

    let database = {
        let database = state.database.lock().await;

        database
            .as_ref()
            .cloned()
            .ok_or_else(|| "Database locale non inizializzato".to_string())?
    };

    /*
     * Interrompiamo l'eventuale task messaggi
     * della sessione precedente.
     *
     * Avviamo quindi lo streaming dei messaggi
     * dell'utente appena autenticato.
     */
    {
        let mut message_task = state.message_task.lock().await;

        if let Some(task) = message_task.take() {
            task.abort();
        }

        let task = spawn_message_task(
            app.clone(),
            network.clone(),
            token.clone(),
            role.clone(),
            username.clone(),
            database.clone(),
        );

        *message_task = Some(task);
    }

    /*
     * Il monitor permanente viene avviato
     * anche quando il login è avvenuto online.
     *
     * Serve a rilevare:
     *
     * ONLINE -> OFFLINE -> ONLINE
     *
     * e a ripristinare la messaggistica
     * dopo una riconnessione.
     *
     * La sottoscrizione delle statistiche
     * ADMIN viene avviata da StatsPanel
     * per il conducente selezionato.
     */
    ensure_connection_monitor(
        app.clone(),
        &state,
        token.clone(),
        role.clone(),
        username.clone(),
        database,
    )
    .await;

    if role.eq_ignore_ascii_case("DRIVER") {
        start_automatic_trip_history_sync(app, username.clone(), token.clone());
    }

    Ok(LoginResult { token, username })
}

// ====================================================
// LOGOUT
// ====================================================

#[tauri::command]
pub async fn logout(state: State<'_, AppState>) -> Result<(), String> {
    let _session_guard = state.session_transition.lock().await;

    /*
     * Interrompiamo il tracking locale,
     * se presente.
     *
     * Il viaggio rimane aperto sul server.
     */
    {
        let mut tracking_task = state.tracking_task.lock().await;

        if let Some(task) = tracking_task.take() {
            task.abort();
        }
    }

    /*
     * Interrompiamo la ricezione dei messaggi.
     */
    {
        let mut message_task = state.message_task.lock().await;

        if let Some(task) = message_task.take() {
            task.abort();
        }
    }

    /*
     * ------------------------------------------------
     * RESET SOTTOSCRIZIONE STATISTICHE
     * ------------------------------------------------
     *
     * Interrompiamo lo stream e cancelliamo
     * il suo identificativo.
     *
     * Manteniamo lo stesso ordine dei lock:
     *
     * 1. stats_subscription_id
     * 2. stats_task
     *
     * Una successiva richiesta di stop
     * proveniente da un vecchio componente
     * non potrà arrestare una sottoscrizione
     * appartenente a una nuova sessione.
     */
    {
        let mut current_subscription_id = state.stats_subscription_id.lock().await;

        let mut stats_task = state.stats_task.lock().await;

        if let Some(task) = stats_task.take() {
            task.abort();
        }

        *current_subscription_id = None;
    }

    /*
     * Interrompiamo il monitor della connessione.
     */
    {
        let mut reconnect_task = state.reconnect_task.lock().await;

        if let Some(task) = reconnect_task.take() {
            task.abort();
        }
    }

    /*
     * Non manteniamo una connessione gRPC
     * riutilizzabile dalla vecchia sessione.
     */
    {
        let mut network = state.network.lock().await;

        *network = None;
    }

    /*
     * Ripristiniamo lo stato interno
     * della disponibilità del server.
     *
     * La dashboard verrà smontata
     * al termine del logout React.
     */
    {
        let mut connected = state.server_connected.lock().await;

        *connected = false;
    }

    /*
     * Cancelliamo soltanto la sessione
     * persistita localmente in Sled.
     *
     * Rimangono:
     * - cache messaggi;
     * - cache viaggi;
     * - client_instance_id.
     */
    {
        let database = state.database.lock().await;

        let database = database
            .as_ref()
            .ok_or_else(|| "Database locale non inizializzato".to_string())?;

        database.clear_session()?;
    }

    /*
     * Cancelliamo i dati della sessione
     * in memoria.
     */
    {
        let mut client_state = state.client.lock().await;

        client_state.clear_session();
    }

    Ok(())
}
