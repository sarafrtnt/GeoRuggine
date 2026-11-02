use std::{collections::HashSet, time::Duration};

use proto::georuggine::{
    GetMessagesToServerRequest, GetMyMessagesRequest, MessageData, SendBroadcastMessageRequest,
    SendDirectMessageRequest, SendMessageToServerRequest, SubscribeMessagesRequest,
};

use tauri::{AppHandle, Emitter, Manager, State};
use tokio::task::JoinHandle;
use tonic::{Code, Request, Status};

use crate::{
    commands::state::invalidate_expired_session,
    database::connection::{CachedMessage, LocalDatabase},
    network::client::NetworkClient,
    state::AppState,
};

// ====================================================
// STRUTTURE MESSAGGI
// ====================================================

#[derive(Debug, Clone, serde::Serialize)]
pub struct MessageEvent {
    pub id: String,
    pub sender_id: String,
    pub receiver_id: String,
    pub content: String,
    pub is_broadcast: bool,
    pub timestamp: i64,
}

// Conversione da protobuf all'evento Tauri.
impl From<MessageData> for MessageEvent {
    fn from(message: MessageData) -> Self {
        Self {
            id: message.id,
            sender_id: message.sender_id,
            receiver_id: message.receiver_id,
            content: message.content,
            is_broadcast: message.is_broadcast,
            timestamp: message.timestamp,
        }
    }
}

// Conversione dall'evento alla cache locale.
impl From<&MessageEvent> for CachedMessage {
    fn from(message: &MessageEvent) -> Self {
        Self {
            id: message.id.clone(),
            sender_id: message.sender_id.clone(),
            receiver_id: message.receiver_id.clone(),
            content: message.content.clone(),
            is_broadcast: message.is_broadcast,
            timestamp: message.timestamp,
        }
    }
}

// Conversione dalla cache locale all'evento.
impl From<CachedMessage> for MessageEvent {
    fn from(message: CachedMessage) -> Self {
        Self {
            id: message.id,
            sender_id: message.sender_id,
            receiver_id: message.receiver_id,
            content: message.content,
            is_broadcast: message.is_broadcast,
            timestamp: message.timestamp,
        }
    }
}

// ====================================================
// GESTIONE CENTRALIZZATA UNAUTHENTICATED
// ====================================================

/*
 * Invalida il JWT rifiutato dal server.
 *
 * La funzione centralizzata controlla che
 * il token appartenga ancora alla sessione
 * attiva prima di invalidarla.
 *
 * Non cancella le cache dei messaggi
 * o dei viaggi presenti in Sled.
 */
async fn invalidate_rejected_token(app: &AppHandle, token: &str) {
    let state = app.state::<AppState>();

    let database = {
        let database = state.database.lock().await;
        database.as_ref().cloned()
    };

    let Some(database) = database else {
        log::error!("Impossibile invalidare il JWT: database locale non inizializzato");
        return;
    };

    if let Err(error) = invalidate_expired_session(
        app,
        &state.client,
        &state.network,
        &state.server_connected,
        &state.tracking_task,
        &state.message_task,
        &state.stats_task,
        &state.stats_subscription_id,
        &database,
        token,
        &state.session_transition,
    )
    .await
    {
        log::error!("Errore durante l'invalidazione della sessione: {}", error);
    }
}

/*
 * I task di ricezione dei messaggi non
 * devono interrompere sé stessi mentre
 * invalidano la sessione.
 *
 * Per questo affidiamo l'invalidazione
 * a un task Tokio indipendente.
 */
fn schedule_token_invalidation(app: AppHandle, token: String) {
    tokio::spawn(async move {
        invalidate_rejected_token(&app, &token).await;
    });
}

/*
 * Gestisce gli errori delle RPC effettuate
 * direttamente dalle Tauri commands.
 *
 * Solo UNAUTHENTICATED invalida la sessione.
 *
 * UNAVAILABLE, DEADLINE_EXCEEDED e gli altri
 * errori non provocano automaticamente logout.
 */
async fn handle_authenticated_rpc_error(app: &AppHandle, token: &str, error: Status) -> String {
    if error.code() == Code::Unauthenticated {
        invalidate_rejected_token(app, token).await;
    }

    error.to_string()
}

// ====================================================
// RICEZIONE MESSAGGI IN TEMPO REALE
// ====================================================

/*
 * 1. Crea un client gRPC autenticato.
 * 2. Apre SubscribeMessages.
 * 3. Recupera lo storico dei messaggi.
 * 4. Riceve i messaggi dallo stream.
 * 5. Li converte in MessageEvent.
 * 6. Li salva nella cache locale Sled.
 * 7. Li inoltra a React tramite new-message.
 *
 * In caso di errori temporanei riprova
 * dopo cinque secondi.
 *
 * In caso di UNAUTHENTICATED richiede
 * l'invalidazione centralizzata della sessione.
 */
pub async fn receive_messages(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    role: String,
    username: String,
    database: LocalDatabase,
) {
    const RETRY_INTERVAL_SECS: u64 = 5;

    /*
     * Gli ID dei messaggi già conosciuti
     * restano in memoria anche dopo un
     * tentativo di riconnessione.
     */
    let mut received_ids = HashSet::<String>::new();

    /*
     * I messaggi già salvati in Sled
     * sono considerati già conosciuti.
     */
    match database.load_messages(&username) {
        Ok(messages) => {
            for message in messages {
                received_ids.insert(message.id);
            }
        }

        Err(error) => {
            log::error!("Errore caricamento cache messaggi: {}", error);
        }
    }

    loop {
        let mut client = match network.authenticated_client(&token) {
            Ok(client) => client,

            Err(error) => {
                log::error!("Errore creazione client gRPC: {}", error);
                return;
            }
        };

        let response = client
            .subscribe_messages(Request::new(SubscribeMessagesRequest {}))
            .await;

        let mut stream = match response {
            Ok(response) => response.into_inner(),

            Err(error) => {
                log::error!("Errore sottoscrizione messaggi: {}", error);

                if error.code() == Code::Unauthenticated {
                    /*
                     * Il JWT è stato rifiutato
                     * durante l'apertura dello stream.
                     */
                    schedule_token_invalidation(app.clone(), token.clone());

                    return;
                }

                tokio::time::sleep(Duration::from_secs(RETRY_INTERVAL_SECS)).await;

                continue;
            }
        };

        /*
         * Recuperiamo lo storico dopo
         * l'apertura dello stream.
         *
         * Viene eseguito anche dopo ogni
         * riconnessione.
         *
         * La deduplicazione tramite received_ids
         * evita di inoltrare nuovamente
         * i messaggi già elaborati.
         */
        if let Err(error) = recover_message_history(
            &app,
            &network,
            &token,
            &role,
            &username,
            &database,
            &mut received_ids,
        )
        .await
        {
            log::error!("Errore durante il recupero dello storico: {}", error);

            if error.code() == Code::Unauthenticated {
                schedule_token_invalidation(app.clone(), token.clone());

                return;
            }

            tokio::time::sleep(Duration::from_secs(RETRY_INTERVAL_SECS)).await;

            continue;
        }

        /*
         * Ricezione dei messaggi in tempo reale.
         */
        while let Some(result) = stream.message().await.transpose() {
            match result {
                Ok(message) => {
                    /*
                     * Non inoltriamo a React
                     * un messaggio già conosciuto.
                     */
                    if !received_ids.contains(&message.id) {
                        let message_id = message.id.clone();
                        let event = MessageEvent::from(message);

                        /*
                         * Salviamo il messaggio nella
                         * cache prima di notificarlo.
                         */
                        if let Err(error) =
                            database.save_message(&username, CachedMessage::from(&event))
                        {
                            log::error!(
                                "Errore salvataggio messaggio nella cache locale: {}",
                                error
                            );
                        }

                        match app.emit("new-message", event) {
                            Ok(()) => {
                                received_ids.insert(message_id);
                            }

                            Err(error) => {
                                log::error!("Errore emissione evento messaggio: {}", error);
                            }
                        }
                    }
                }

                Err(error) => {
                    log::error!("Errore durante la ricezione dei messaggi: {}", error);

                    if error.code() == Code::Unauthenticated {
                        schedule_token_invalidation(app.clone(), token.clone());

                        return;
                    }

                    /*
                     * DATA_LOSS e gli altri errori
                     * interrompono lo stream corrente.
                     *
                     * Il loop esterno tenterà una
                     * nuova sottoscrizione dopo 5 secondi.
                     */
                    break;
                }
            }
        }

        /*
         * Lo stream è terminato oppure
         * si è verificato un errore.
         */
        tokio::time::sleep(Duration::from_secs(RETRY_INTERVAL_SECS)).await;
    }
}

/*
 * Avvia il task Tokio dedicato
 * alla ricezione dei messaggi.
 */
pub fn spawn_message_task(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    role: String,
    username: String,
    database: LocalDatabase,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        receive_messages(app, network, token, role, username, database).await;
    })
}

// ====================================================
// RECUPERO STORICO MESSAGGI
// ====================================================

/*
 * Recupera i messaggi persi durante
 * una disconnessione e li inoltra a React.
 *
 * DRIVER:
 * - messaggi diretti ricevuti;
 * - messaggi broadcast.
 *
 * ADMIN:
 * - messaggi diretti e broadcast;
 * - messaggi inviati dai DRIVER al server.
 */
async fn recover_message_history(
    app: &AppHandle,
    network: &NetworkClient,
    token: &str,
    role: &str,
    username: &str,
    database: &LocalDatabase,
    received_ids: &mut HashSet<String>,
) -> Result<(), Status> {
    let mut client = network
        .authenticated_client(token)
        .map_err(Status::unauthenticated)?;

    let response = client
        .get_my_messages(Request::new(GetMyMessagesRequest {}))
        .await?
        .into_inner();

    for message in response.messages {
        if !received_ids.contains(&message.id) {
            let message_id = message.id.clone();
            let event = MessageEvent::from(message);

            database
                .save_message(username, CachedMessage::from(&event))
                .map_err(|error| {
                    Status::internal(format!("Errore salvataggio cache messaggi: {}", error))
                })?;

            app.emit("new-message", event).map_err(|error| {
                Status::internal(format!("Errore emissione evento Tauri: {}", error))
            })?;

            received_ids.insert(message_id);
        }
    }

    if role.eq_ignore_ascii_case("ADMIN") {
        let response = client
            .get_messages_to_server(Request::new(GetMessagesToServerRequest {}))
            .await?
            .into_inner();

        for message in response.messages {
            if !received_ids.contains(&message.id) {
                let message_id = message.id.clone();
                let event = MessageEvent::from(message);

                database
                    .save_message(username, CachedMessage::from(&event))
                    .map_err(|error| {
                        Status::internal(format!("Errore salvataggio cache messaggi: {}", error))
                    })?;

                app.emit("new-message", event).map_err(|error| {
                    Status::internal(format!("Errore emissione evento Tauri: {}", error))
                })?;

                received_ids.insert(message_id);
            }
        }
    }

    Ok(())
}

// ====================================================
// GET CACHED MESSAGE HISTORY
// ====================================================

/*
 * Recupera lo storico dei messaggi
 * salvato localmente in Sled.
 *
 * Non contatta il server.
 */
#[tauri::command]
pub async fn get_cached_message_history(
    state: State<'_, AppState>,
) -> Result<Vec<MessageEvent>, String> {
    let username = {
        let client_state = state.client.lock().await;

        client_state
            .username
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?
    };

    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| "Database locale non inizializzato".to_string())?;

    let messages = database.load_messages(&username)?;

    Ok(messages.into_iter().map(MessageEvent::from).collect())
}

// ====================================================
// GET MESSAGE HISTORY
// ====================================================

/*
 * Recupera lo storico dal server.
 *
 * Il risultato viene ordinato
 * cronologicamente e salvato nella
 * cache locale dell'utente.
 */
#[tauri::command]
pub async fn get_message_history(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<MessageEvent>, String> {
    let (token, role, username) = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .clone()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        let username = client_state
            .username
            .clone()
            .ok_or_else(|| "Username utente non disponibile".to_string())?;

        (token, role, username)
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let response = match client
        .get_my_messages(Request::new(GetMyMessagesRequest {}))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            return Err(handle_authenticated_rpc_error(&app, &token, error).await);
        }
    };

    let mut messages: Vec<MessageEvent> = response
        .messages
        .into_iter()
        .map(MessageEvent::from)
        .collect();

    if role.eq_ignore_ascii_case("ADMIN") {
        let response = match client
            .get_messages_to_server(Request::new(GetMessagesToServerRequest {}))
            .await
        {
            Ok(response) => response.into_inner(),

            Err(error) => {
                return Err(handle_authenticated_rpc_error(&app, &token, error).await);
            }
        };

        messages.extend(response.messages.into_iter().map(MessageEvent::from));
    }

    messages.sort_by(|left, right| {
        left.timestamp
            .cmp(&right.timestamp)
            .then_with(|| left.id.cmp(&right.id))
    });

    /*
     * Dopo il recupero autorevole
     * aggiorniamo la cache locale.
     */
    {
        let database = state.database.lock().await;

        let database = database
            .as_ref()
            .ok_or_else(|| "Database locale non inizializzato".to_string())?;

        let cached_messages: Vec<CachedMessage> =
            messages.iter().map(CachedMessage::from).collect();

        database.save_messages(&username, &cached_messages)?;
    }

    Ok(messages)
}

// ====================================================
// SEND MESSAGE TO SERVER
// ====================================================

/*
 * Permette al DRIVER di inviare
 * un messaggio al server.
 *
 * Il JWT identifica il mittente.
 */
#[tauri::command]
pub async fn send_message_to_server(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<String, String> {
    let content = content.trim();

    if content.is_empty() {
        return Err("Il messaggio non può essere vuoto".to_string());
    }

    let token = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .as_deref()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        if !role.eq_ignore_ascii_case("DRIVER") {
            return Err("Solo i DRIVER possono inviare messaggi al server".to_string());
        }

        token
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let response = match client
        .send_message_to_server(Request::new(SendMessageToServerRequest {
            content: content.to_string(),
        }))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            return Err(handle_authenticated_rpc_error(&app, &token, error).await);
        }
    };

    if !response.success {
        return Err(response.message);
    }

    Ok(response.message)
}

// ====================================================
// SEND DIRECT MESSAGE
// ====================================================

/*
 * Permette all'ADMIN di inviare
 * un messaggio a uno specifico DRIVER.
 */
#[tauri::command]
pub async fn send_direct_message(
    app: AppHandle,
    state: State<'_, AppState>,
    receiver_id: String,
    content: String,
) -> Result<String, String> {
    let receiver_id = receiver_id.trim();
    let content = content.trim();

    if receiver_id.is_empty() {
        return Err("Inserisci l'UUID del destinatario".to_string());
    }

    uuid::Uuid::parse_str(receiver_id).map_err(|_| "UUID destinatario non valido".to_string())?;

    if content.is_empty() {
        return Err("Il messaggio non può essere vuoto".to_string());
    }

    let token = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .as_deref()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        if !role.eq_ignore_ascii_case("ADMIN") {
            return Err("Solo gli ADMIN possono inviare messaggi diretti".to_string());
        }

        token
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let response = match client
        .send_direct_message(Request::new(SendDirectMessageRequest {
            receiver_id: receiver_id.to_string(),
            content: content.to_string(),
        }))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            return Err(handle_authenticated_rpc_error(&app, &token, error).await);
        }
    };

    if !response.success {
        return Err(response.message);
    }

    Ok(response.message)
}

// ====================================================
// SEND BROADCAST MESSAGE
// ====================================================

/*
 * Permette all'ADMIN di inviare
 * un messaggio broadcast a tutti i DRIVER.
 */
#[tauri::command]
pub async fn send_broadcast_message(
    app: AppHandle,
    state: State<'_, AppState>,
    content: String,
) -> Result<String, String> {
    let content = content.trim();

    if content.is_empty() {
        return Err("Il messaggio non può essere vuoto".to_string());
    }

    let token = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .as_deref()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        if !role.eq_ignore_ascii_case("ADMIN") {
            return Err("Solo gli ADMIN possono inviare messaggi broadcast".to_string());
        }

        token
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let response = match client
        .send_broadcast_message(Request::new(SendBroadcastMessageRequest {
            content: content.to_string(),
        }))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            return Err(handle_authenticated_rpc_error(&app, &token, error).await);
        }
    };

    if !response.success {
        return Err(response.message);
    }

    Ok(response.message)
}
