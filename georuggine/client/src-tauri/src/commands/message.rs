use std::{
    collections::HashSet,
    time::Duration,
};

use proto::georuggine::{
    GetMyMessagesRequest,
    GetMessagesToServerRequest,
    MessageData,
    SendMessageToServerRequest,
    SubscribeMessagesRequest,
    SendDirectMessageRequest,
    SendBroadcastMessageRequest,
};

use tauri::{AppHandle, Emitter, State};
use tonic::Request;

use crate::{
    database::connection::{
        CachedMessage,
        LocalDatabase,
    },
    state::AppState,
    network::client::NetworkClient,
};

use tokio::task::JoinHandle;


#[derive(Debug, Clone, serde::Serialize)]
pub struct MessageEvent {
    pub id: String,
    pub sender_id: String,
    pub receiver_id: String,
    pub content: String,
    pub is_broadcast: bool,
    pub timestamp: i64,
}


// conversione da un messaggio protobuf alla
// struttura che verrà usata negli eventi Tauri.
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


// Conversione dal messaggio usato dalla UI
// alla struttura persistita nella cache locale.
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


// Conversione dalla cache locale
// alla struttura usata dagli eventi Tauri.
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


// RECEIVE_MESSAGE
/*

*implementazione della ricezione dei messaggi in tempo reale dal server gRPC.

* 1. Crea un client gRPC autenticato
* utilizzando il JWT della sessione
* 2. Chiama SubscribeMessages, aprendo
* una connessione di streaming verso il server
* 3. Recupera lo storico dei messaggi
* 4. Riceve i messaggi uno alla volta
* attraverso stream.message().await
* 5. Converte ogni messaggio da MessageData in MessageEvent
* e lo inoltra a React mediante l'evento Tauri new-message
* 6. Salva i messaggi nella cache locale
* 7. Se l'emissione dell'evento Tauri fallisce,
* registra l'errore nei log.

* ATTESA 5 SECONDI PRIMA DI RICONNETTERSI

 * Se si verifica un errore nella creazione del client gRPC,
 * nell'apertura dello stream o durante la ricezione dei messaggi,
 * oppure se lo stream si chiude, attende 5 secondi
 * prima di tentare una nuova sottoscrizione.

 */
pub async fn receive_messages(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    //role: durante il recupero dello storico dei messaggi bisogna distinguere driver e admin
    role: String,
    username: String,
    database: LocalDatabase,
) {
    const RETRY_INTERVAL_SECS: u64 = 5;

    // Memorizza gli ID dei messaggi già inoltrati a React.
    // prima del loop per poterli mantenere anche dopo eventuali riconnessioni
    let mut received_ids = HashSet::<String>::new();


    // I messaggi già presenti nella cache sono considerati
    // già conosciuti da questa installazione.
    match database.load_messages(&username) {
        Ok(messages) => {
            for message in messages {
                received_ids.insert(message.id);
            }
        }

        Err(error) => {
            log::error!(
                "Errore caricamento cache messaggi: {}",
                error
            );
        }
    }


    loop {
        let mut client = match network.authenticated_client(&token) {
            Ok(client) => client,

            Err(error) => {
                log::error!(
                    "Errore creazione client gRPC: {}",
                    error
                );

                return;
            }
        };


        let response = client
            .subscribe_messages(
                Request::new(
                    SubscribeMessagesRequest {}
                )
            )
            .await;


        let mut stream = match response {
            Ok(response) => response.into_inner(),

            Err(error) => {
                log::error!(
                    "Errore sottoscrizione messaggi: {}",
                    error
                );


                // Se il JWT non è valido o è scaduto,
                // interrompe il task di ricezione dei messaggi
                // senza tentare riconnessioni.
                if error.code() == tonic::Code::Unauthenticated {
                    log::error!(
                        "JWT non valido o scaduto: interrompo la sottoscrizione"
                    );

                    return;
                }


                // introduco un'attesa di 5 sec per gli altri errori
                // evitando riconnessioni continue
                tokio::time::sleep(
                    Duration::from_secs(
                        RETRY_INTERVAL_SECS
                    )
                )
                .await;


                continue;
            }
        };


        // Recupera lo storico dopo l'apertura dello stream.
        // Viene eseguito anche dopo ogni riconnessione.

        /*
         * Se il recupero fallisce Il client apre una nuova
         * sottoscrizione e riprova a recuperare lo storico.
         * Gli ID già registrati in received_ids rimangono disponibili,
         * evitando di inoltrare nuovamente i messaggi già elaborati.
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
            log::error!(
                "Errore durante il recupero dello storico: {}",
                error
            );


            if error.code() == tonic::Code::Unauthenticated {
                log::error!(
                    "JWT non valido o scaduto: interrompo il recupero dei messaggi"
                );

                return;
            }


            // Riprova dopo 5 secondi.
            tokio::time::sleep(
                Duration::from_secs(
                    RETRY_INTERVAL_SECS
                )
            )
            .await;


            continue;
        }


        while let Some(result) =
            stream.message().await.transpose()
        {
            match result {
                Ok(message) => {

                    // Controlla se il messaggio è già stato
                    // inoltrato a React.
                    if !received_ids.contains(
                        &message.id
                    ) {
                        let message_id =
                            message.id.clone();


                        let event =
                            MessageEvent::from(
                                message
                            );


                        // Il messaggio viene salvato nella cache
                        // prima di essere notificato alla UI.
                        if let Err(error) =
                            database.save_message(
                                &username,
                                CachedMessage::from(
                                    &event
                                ),
                            )
                        {
                            log::error!(
                                "Errore salvataggio messaggio nella cache locale: {}",
                                error
                            );
                        }


                        match app.emit(
                            "new-message",
                            event
                        ) {
                            Ok(()) => {

                                // Memorizza l'ID solo dopo
                                // l'emissione riuscita.
                                received_ids.insert(
                                    message_id
                                );
                            }

                            Err(error) => {
                                log::error!(
                                    "Errore emissione evento messaggio: {}",
                                    error
                                );
                            }
                        }
                    }
                }


                Err(error) => {
                    log::error!(
                        "Errore durante la ricezione dei messaggi: {}",
                        error
                    );


                    // UNAUTHENTICATED durante la ricezione:
                    // interrompe definitivamente il task,
                    // evitando tentativi inutili.
                    if error.code()
                        == tonic::Code::Unauthenticated
                    {
                        log::error!(
                            "JWT non valido o scaduto: interrompo la ricezione dei messaggi"
                        );

                        return;
                    }


                    // DATA_LOSS e altri errori interrompono lo stream.
                    // Il loop esterno tenterà la riconnessione dopo
                    // 5 secondi e recupererà lo storico dei messaggi.
                    break;
                }
            }
        }


        // Lo stream è terminato oppure si è verificato
        // un errore durante la ricezione.
        // Aspettiamo 5 secondi prima di aprire
        // una nuova sottoscrizione.
        tokio::time::sleep(
            Duration::from_secs(
                RETRY_INTERVAL_SECS
            )
        )
        .await;
    }
}


/* SPAWN_MESSAGE_TASK

* Avvia la ricezione dei messaggi in un task Tokio asincrono e indipendente.
* importante perchè la ricezione dei messaggi deve rimanere attiva senza bloccare
* l'interfaccia
*/
pub fn spawn_message_task(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    role: String,
    username: String,
    database: LocalDatabase,
) -> JoinHandle<()> {

    tokio::spawn(
        async move {
            receive_messages(
                app,
                network,
                token,
                role,
                username,
                database,
            )
            .await;
        }
    )
}


/* RECOVER_MESSAGE_HISTORY

* Recupera la cronologia dei messaggi persi durante
* una disconnessione e li inoltra tramite eventi Tauri
* DRIVER: recupera i messaggi diretti ricevuti e i broadcast.
* ADMIN: recupera gli stessi messaggi e, in più, quelli inviati dai DRIVER al server.
*/
async fn recover_message_history(
    app: &AppHandle,
    network: &NetworkClient,
    token: &str,
    role: &str,
    username: &str,
    database: &LocalDatabase,
    received_ids: &mut HashSet<String>,
) -> Result<(), tonic::Status> {

    let mut client =
        network
            .authenticated_client(
                token
            )
            .map_err(
                tonic::Status::unauthenticated
            )?;


    let response =
        client
            .get_my_messages(
                Request::new(
                    GetMyMessagesRequest {}
                )
            )
            .await?
            .into_inner();


    for message in response.messages {

        // evito duplicazione di messaggi
        // Inoltra il messaggio solo se non è già stato ricevuto.
        if !received_ids.contains(
            &message.id
        ) {
            let message_id =
                message.id.clone();


            let event =
                MessageEvent::from(
                    message
                );


            database
                .save_message(
                    username,
                    CachedMessage::from(
                        &event
                    ),
                )
                .map_err(|error| {
                    tonic::Status::internal(
                        format!(
                            "Errore salvataggio cache messaggi: {}",
                            error
                        )
                    )
                })?;


            app.emit(
                "new-message",
                event
            )
            .map_err(|error| {
                tonic::Status::internal(
                    format!(
                        "Errore emissione evento Tauri: {}",
                        error
                    )
                )
            })?;


            received_ids.insert(
                message_id
            );
        }
    }


    if role.eq_ignore_ascii_case(
        "ADMIN"
    ) {
        let response =
            client
                .get_messages_to_server(
                    Request::new(
                        GetMessagesToServerRequest {}
                    )
                )
                .await?
                .into_inner();


        for message in response.messages {

            // Evita di inoltrare messaggi già ricevuti per ADMIN
            if !received_ids.contains(
                &message.id
            ) {
                let message_id =
                    message.id.clone();


                let event =
                    MessageEvent::from(
                        message
                    );


                database
                    .save_message(
                        username,
                        CachedMessage::from(
                            &event
                        ),
                    )
                    .map_err(|error| {
                        tonic::Status::internal(
                            format!(
                                "Errore salvataggio cache messaggi: {}",
                                error
                            )
                        )
                    })?;


                app.emit(
                    "new-message",
                    event
                )
                .map_err(|error| {
                    tonic::Status::internal(
                        format!(
                            "Errore emissione evento Tauri: {}",
                            error
                        )
                    )
                })?;


                received_ids.insert(
                    message_id
                );
            }
        }
    }


    Ok(())
}


/*
 * GET_CACHED_MESSAGE_HISTORY
 *
 * Recupera lo storico dei messaggi salvato
 * localmente in Sled per l'utente autenticato.
 *
 * Non contatta il server.
 */
#[tauri::command]
pub async fn get_cached_message_history(
    state: State<'_, AppState>,
) -> Result<Vec<MessageEvent>, String> {

    let username = {
        let client_state =
            state.client.lock().await;


        client_state
            .username
            .clone()
            .ok_or_else(|| {
                "Utente non autenticato"
                    .to_string()
            })?
    };


    let database =
        state.database.lock().await;


    let database =
        database
            .as_ref()
            .ok_or_else(|| {
                "Database locale non inizializzato"
                    .to_string()
            })?;


    let messages =
        database
            .load_messages(
                &username
            )?;


    Ok(
        messages
            .into_iter()
            .map(
                MessageEvent::from
            )
            .collect()
    )
}


/* GET_MESSAGE_HISTORY
* serve a recuperare tutti i messaggi già salvati
* sul server e mostrarli nella dashboard React,
* anche se l'utente non era collegato quando
* sono stati inviati.
*/
#[tauri::command]
pub async fn get_message_history(
    state: State<'_, AppState>,
) -> Result<Vec<MessageEvent>, String> {

    // Recupera token JWT, ruolo e username dalla sessione.
    let (
        token,
        role,
        username,
    ) = {
        let client_state =
            state.client.lock().await;


        let token =
            client_state
                .token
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


        let username =
            client_state
                .username
                .clone()
                .ok_or_else(|| {
                    "Username utente non disponibile"
                        .to_string()
                })?;


        (
            token,
            role,
            username,
        )
    };


    // Recupera il NetworkClient condiviso.
    let network = {
        let network =
            state.network.lock().await;


        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    // Recupera messaggi diretti e broadcast.
    let response =
        client
            .get_my_messages(
                Request::new(
                    GetMyMessagesRequest {}
                )
            )
            .await
            .map_err(|error| {
                error.to_string()
            })?
            .into_inner();


    let mut messages:
        Vec<MessageEvent> =
        response
            .messages
            .into_iter()
            .map(
                MessageEvent::from
            )
            .collect();


    // Gli ADMIN recuperano anche i messaggi inviati al server.
    if role.eq_ignore_ascii_case(
        "ADMIN"
    ) {
        let response =
            client
                .get_messages_to_server(
                    Request::new(
                        GetMessagesToServerRequest {}
                    )
                )
                .await
                .map_err(|error| {
                    error.to_string()
                })?
                .into_inner();


        messages.extend(
            response
                .messages
                .into_iter()
                .map(
                    MessageEvent::from
                )
        );
    }


    // Ordina lo storico cronologicamente.
    messages.sort_by(
        |left, right| {
            left.timestamp
                .cmp(&right.timestamp)
                .then_with(|| {
                    left.id.cmp(
                        &right.id
                    )
                })
        }
    );


    // Dopo il recupero autorevole dal server,
    // aggiorna la cache locale dell'utente.
    {
        let database =
            state.database.lock().await;


        let database =
            database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato"
                        .to_string()
                })?;


        let cached_messages:
            Vec<CachedMessage> =
            messages
                .iter()
                .map(
                    CachedMessage::from
                )
                .collect();


        database.save_messages(
            &username,
            &cached_messages,
        )?;
    }


    Ok(messages)
}


/*
 * SEND_MESSAGE_TO_SERVER
 *
 * Permette al DRIVER di inviare un messaggio al server.
 * Il JWT identifica il mittente, quindi non dobbiamo
 * chiedere al frontend di specificare il suo UUID.
 */
#[tauri::command]
pub async fn send_message_to_server(
    state: State<'_, AppState>,
    content: String,
) -> Result<String, String> {

    // Verifica che il messaggio non sia vuoto.
    let content = content.trim();

    if content.is_empty() {
        return Err(
            "Il messaggio non può essere vuoto"
                .to_string()
        );
    }


    // Recupera il JWT e il ruolo dalla sessione.
    let token = {
        let client_state =
            state.client.lock().await;


        let token =
            client_state
                .token
                .clone()
                .ok_or_else(|| {
                    "Utente non autenticato"
                        .to_string()
                })?;


        let role =
            client_state
                .role
                .as_deref()
                .ok_or_else(|| {
                    "Ruolo utente non disponibile"
                        .to_string()
                })?;


        if !role.eq_ignore_ascii_case(
            "DRIVER"
        ) {
            return Err(
                "Solo i DRIVER possono inviare messaggi al server"
                    .to_string()
            );
        }


        token
    };


    // Recupera la connessione gRPC condivisa.
    let network = {
        let network =
            state.network.lock().await;


        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    // Crea un client gRPC autenticato tramite JWT.
    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    // Invia il messaggio al server.
    let response =
        client
            .send_message_to_server(
                Request::new(
                    SendMessageToServerRequest {
                        content:
                            content.to_string(),
                    }
                )
            )
            .await
            .map_err(|error| {
                error.to_string()
            })?
            .into_inner();


    if !response.success {
        return Err(
            response.message
        );
    }


    Ok(
        response.message
    )
}


/*
 * SEND_DIRECT_MESSAGE
 *
 * Permette all'ADMIN di inviare un messaggio
 * a uno specifico DRIVER, identificato tramite UUID.
 */
#[tauri::command]
pub async fn send_direct_message(
    state: State<'_, AppState>,
    receiver_id: String,
    content: String,
) -> Result<String, String> {

    // Controlla che il destinatario e il messaggio non siano vuoti.
    let receiver_id =
        receiver_id.trim();

    let content =
        content.trim();


    if receiver_id.is_empty() {
        return Err(
            "Inserisci l'UUID del destinatario"
                .to_string()
        );
    }


    // Verifica che il destinatario sia un UUID valido.
    uuid::Uuid::parse_str(
        receiver_id
    )
    .map_err(|_| {
        "UUID destinatario non valido"
            .to_string()
    })?;


    if content.is_empty() {
        return Err(
            "Il messaggio non può essere vuoto"
                .to_string()
        );
    }


    // Recupera il JWT e verifica il ruolo ADMIN.
    let token = {
        let client_state =
            state.client.lock().await;


        let token =
            client_state
                .token
                .clone()
                .ok_or_else(|| {
                    "Utente non autenticato"
                        .to_string()
                })?;


        let role =
            client_state
                .role
                .as_deref()
                .ok_or_else(|| {
                    "Ruolo utente non disponibile"
                        .to_string()
                })?;


        if !role.eq_ignore_ascii_case(
            "ADMIN"
        ) {
            return Err(
                "Solo gli ADMIN possono inviare messaggi diretti"
                    .to_string()
            );
        }


        token
    };


    // Recupera la connessione gRPC.
    let network = {
        let network =
            state.network.lock().await;


        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    // Crea un client gRPC autenticato.
    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    // Invia il messaggio al destinatario.
    let response =
        client
            .send_direct_message(
                Request::new(
                    SendDirectMessageRequest {
                        receiver_id:
                            receiver_id
                                .to_string(),

                        content:
                            content
                                .to_string(),
                    }
                )
            )
            .await
            .map_err(|error| {
                error.to_string()
            })?
            .into_inner();


    // Verifica la conferma restituita dal server.
    if !response.success {
        return Err(
            response.message
        );
    }


    Ok(
        response.message
    )
}


/*
 * SEND_BROADCAST_MESSAGE
 *
 * Permette all'ADMIN di inviare un messaggio
 * broadcast, destinato a tutti i DRIVER.
 *
 *
 * Nel messaggio diretto avevamo bisogno di receiver_id,
 * perché dovevamo indicare un destinatario specifico.
 * Nel broadcast, invece, inviamo soltanto content.
 * Sarà il server a gestire la distribuzione del messaggio
 * agli utenti autorizzati a riceverlo.
 */
#[tauri::command]
pub async fn send_broadcast_message(
    state: State<'_, AppState>,
    content: String,
) -> Result<String, String> {

    // Verifica che il messaggio non sia vuoto.
    let content =
        content.trim();


    if content.is_empty() {
        return Err(
            "Il messaggio non può essere vuoto"
                .to_string()
        );
    }


    // Recupera il JWT e verifica il ruolo ADMIN.
    let token = {
        let client_state =
            state.client.lock().await;


        let token =
            client_state
                .token
                .clone()
                .ok_or_else(|| {
                    "Utente non autenticato"
                        .to_string()
                })?;


        let role =
            client_state
                .role
                .as_deref()
                .ok_or_else(|| {
                    "Ruolo utente non disponibile"
                        .to_string()
                })?;


        if !role.eq_ignore_ascii_case(
            "ADMIN"
        ) {
            return Err(
                "Solo gli ADMIN possono inviare messaggi broadcast"
                    .to_string()
            );
        }


        token
    };


    // Recupera la connessione gRPC condivisa.
    let network = {
        let network =
            state.network.lock().await;


        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    // Crea un client gRPC autenticato.
    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    // Invia il messaggio broadcast.
    let response =
        client
            .send_broadcast_message(
                Request::new(
                    SendBroadcastMessageRequest {
                        content:
                            content
                                .to_string(),
                    }
                )
            )
            .await
            .map_err(|error| {
                error.to_string()
            })?
            .into_inner();


    // Verifica la risposta del server.
    if !response.success {
        return Err(
            response.message
        );
    }


    Ok(
        response.message
    )
}