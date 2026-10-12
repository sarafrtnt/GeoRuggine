use tonic::{Request, Response, Status};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;
use std::pin::Pin;
use tokio_stream::Stream;

use proto::georuggine::{
    Ack,
    GetMyMessagesRequest,
    MessageData,
    MessagesResponse,
    SendBroadcastMessageRequest,
    SendDirectMessageRequest,
    SendMessageToServerRequest,
    SubscribeMessagesRequest,
    GetMessagesToServerRequest,
};

use crate::{
    models::message::Message,
    services::message_service::MessageError,
};

use super::georuggine_controller::GeoRuggineController;

/*
 *  Pin<Box<...>>: fornisce il tipo di stream utilizzabile con Tonic, senza esporre il tipo concreto della sua implementazione.
 *  servirà per la funzione subscribe_messages, che restituirà uno stream di messaggi in tempo reale.
 */
pub type MessageStream =
    Pin<Box<dyn Stream<Item = Result<MessageData, Status>> + Send>>;

impl GeoRuggineController {

    /*
     * Conversione dal model persistente
     * al messaggio protobuf.
     */
    fn message_to_proto(
        message: Message,
    ) -> MessageData {
        MessageData {
            id:
                message.id.to_string(),

            sender_id:
                message
                    .sender_id
                    .map(
                        |id| id.to_string()
                    )
                    .unwrap_or_default(),

            receiver_id:
                message
                    .receiver_id
                    .map(
                        |id| id.to_string()
                    )
                    .unwrap_or_default(),

            content:
                message.content,

            is_broadcast:
                message.is_broadcast,

            timestamp:
                message
                    .created_at
                    .timestamp(),
        }
    }


    /*
    * Sottoscrizione ai messaggi in tempo reale.
    *
    * DRIVER:
    * - riceve i messaggi diretti al proprio UUID;
    * - riceve i broadcast.
    *
    * ADMIN:
    * - riceve i messaggi diretti al proprio UUID;
    * - riceve i broadcast;
    * - riceve i messaggi inviati dagli utenti al server.
    */
    pub async fn handle_subscribe_messages(
        &self,
        request: Request<SubscribeMessagesRequest>,
    ) -> Result<Response<MessageStream>, Status> {

        /*  
         *  Recupera dal token JWT i dati dell'utente autenticato.
         *  I claims contengono informazioni come l'UUID e il ruolo (DRIVER o ADMIN).
        */
        let claims = self.get_claims_from_request(&request)?;

        /*  
         *  Estrae l'UUID dell'utente dai claims.
         *  claims.uid è una stringa, quindi la convertiamo nel tipo Uuid.
         *  Se la stringa non rappresenta un UUID valido, restituiamo
         *  un errore gRPC UNAUTHENTICATED.
        */
        let user_id = uuid::Uuid::parse_str(&claims.uid)
            .map_err(|_| Status::unauthenticated("Invalid user id in token"))?;

        let is_admin = claims.role.eq_ignore_ascii_case("ADMIN");

        // Crea un ricevitore per questa sottoscrizione
        let receiver = self.message_service.subscribe();

        // Converte il canale Tokio in uno stream
        let stream = BroadcastStream::new(receiver)
            .filter_map(move |result| {
                match result {
                    Ok(message) => {
                        // Un messaggio inviato da un utente al server ha:
                        // - sender_id valorizzato
                        // - receiver_id assente
                        // - is_broadcast = false
                        let is_message_to_server =
                            message.sender_id.is_some()
                            && message.receiver_id.is_none()
                            && !message.is_broadcast;

                        // Verifica se il messaggio può essere ricevuto
                        // dall'utente che ha aperto lo stream.
                        let can_receive =
                            // I broadcast sono visibili a tutti gli utenti autenticati.
                            message.is_broadcast

                            // Un messaggio diretto è visibile soltanto al destinatario.
                            || message.receiver_id == Some(user_id)

                            // I messaggi inviati al server sono visibili soltanto agli ADMIN.
                            || (is_admin && is_message_to_server);

                        // Inoltra soltanto i messaggi autorizzati.
                        if can_receive {
                            Some(Ok(Self::message_to_proto(message)))
                        } else {
                            None
                        }
                    }
                    Err(tokio_stream::wrappers::errors::BroadcastStreamRecvError::Lagged(n)) => {
                        eprintln!(
                            "Ricevitore broadcast in ritardo: {} messaggi persi",
                            n
                        );

                        Some(Err(Status::data_loss(
                            format!(
                                "Persi {} messaggi in tempo reale. Recuperare lo storico.",
                                n
                            )
                        )))
                    }
                }
            });

        Ok(Response::new(Box::pin(stream) as MessageStream))
    }

    /*
     * UTENTE -> SERVER
     */
    pub async fn handle_send_message_to_server(
        &self,
        request: Request<SendMessageToServerRequest>,
    ) -> Result<Response<Ack>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;


        let data =
            request.into_inner();


        let content =
            data.content.trim();


        if content.is_empty() {
            return Err(
                Status::invalid_argument(
                    "Il messaggio non può essere vuoto"
                )
            );
        }


        self.message_service
            .send_user_to_server(
                user_id,
                content,
            )
            .await
            .map_err(|error| {
                match error {
                    // Il messaggio è vuoto oppure contiene soltanto spazi.
                    MessageError::EmptyContent => {
                        Status::invalid_argument(
                            "Il messaggio non può essere vuoto"
                        )
                    }

                    // Si è verificato un errore durante l'accesso a PostgreSQL.
                    MessageError::Database(error) => {
                        eprintln!(
                            "Errore database durante l'invio del messaggio al server: {}",
                            error
                        );

                        Status::internal(
                            "Errore nel salvataggio del messaggio"
                        )
                    }

                    // Questo caso non è previsto perché il messaggio
                    // è destinato al server, non a un utente specifico.
                    MessageError::ReceiverNotFound => {
                        Status::internal(
                            "Errore inatteso nell'invio del messaggio"
                        )
                    }
                }
            })?;


        println!(
            "Messaggio ricevuto dall'utente {}: {}",
            user_id,
            content
        );


        Ok(
            Response::new(
                Ack {
                    success: true,

                    message:
                        "Messaggio inviato al server"
                            .to_string(),
                }
            )
        )
    }


    /*
     * RECUPERO MESSAGGI UTENTE
     */
    pub async fn handle_get_my_messages(
        &self,
        request: Request<GetMyMessagesRequest>,
    ) -> Result<Response<MessagesResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;


        let messages =
            self.message_service
                .get_user_messages(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel recupero dei messaggi: {}",
                            error
                        )
                    )
                })?;


        let messages =
            messages
                .into_iter()
                .map(
                    Self::message_to_proto
                )
                .collect();


        Ok(
            Response::new(
                MessagesResponse {
                    success: true,

                    message:
                        "Messaggi recuperati correttamente"
                            .to_string(),

                    messages,
                }
            )
        )
    }


    /*
    * Recupera lo storico dei messaggi
    * inviati dagli utenti al server.
    *
    * Operazione riservata agli ADMIN.
    */
    pub async fn handle_get_messages_to_server(
        &self,
        request: Request<GetMessagesToServerRequest>,
    ) -> Result<Response<MessagesResponse>, Status> {

        // Verifica il JWT e controlla che il ruolo sia ADMIN.
        self.require_admin(&request)?;

        // Recupera da PostgreSQL i messaggi inviati al server.
        let messages = self.message_service
            .get_messages_to_server()
            .await
            .map_err(|_| {
                Status::internal(
                    "Errore nel recupero dei messaggi inviati al server"
                )
            })?;

        // Converte i messaggi del database nel formato protobuf.
        let messages = messages
            .into_iter()
            .map(Self::message_to_proto)
            .collect();

        // Restituisce lo storico all'amministratore.
        Ok(Response::new(MessagesResponse {
            success: true,
            message: "Messaggi recuperati correttamente".to_string(),
            messages,
        }))
    }


    /*
     * ADMIN -> SINGOLO UTENTE
     */
    pub async fn handle_send_direct_message(
        &self,
        request: Request<SendDirectMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.require_admin(
            &request
        )?;


        let data =
            request.into_inner();


        let receiver_id =
            Self::parse_uuid(
                &data.receiver_id,
                "receiver_id",
            )?;


        let content =
            data.content.trim();


        if content.is_empty() {
            return Err(
                Status::invalid_argument(
                    "Il messaggio non può essere vuoto"
                )
            );
        }


        self.message_service
            .send_direct(
                receiver_id,
                content,
            )
            
            /* 
            * Gestione degli errori applicativi:
            * - ReceiverNotFound -> NOT_FOUND
            * - EmptyContent     -> INVALID_ARGUMENT
            * - Database         -> INTERNAL
            */
            .await
            .map_err(|error| {
                match error {
                    // Il destinatario non esiste nel database.
                    MessageError::ReceiverNotFound => {
                        Status::not_found("Il destinatario non esiste")
                    }

                    // Il messaggio è vuoto oppure contiene soltanto spazi.
                    MessageError::EmptyContent => {
                        Status::invalid_argument("Il messaggio non può essere vuoto")
                    }

                    // Si è verificato un errore durante l'accesso a PostgreSQL.
                    MessageError::Database(error) => {
                        eprintln!("Errore database durante l'invio del messaggio: {}", error);

                        Status::internal("Errore nell'invio del messaggio diretto")
                    }
                }
            })?;


        println!(
            "Messaggio diretto inviato all'utente {}: {}",
            receiver_id,
            content
        );


        Ok(
            Response::new(
                Ack {
                    success: true,

                    message:
                        "Messaggio diretto inviato"
                            .to_string(),
                }
            )
        )
    }


    /*
     * ADMIN -> BROADCAST
     */
    pub async fn handle_send_broadcast_message(
        &self,
        request: Request<SendBroadcastMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.require_admin(
            &request
        )?;


        let data =
            request.into_inner();


        let content =
            data.content.trim();


        if content.is_empty() {
            return Err(
                Status::invalid_argument(
                    "Il messaggio non può essere vuoto"
                )
            );
        }


        self.message_service
            .send_broadcast(
                content
            )
            .await
            .map_err(|error| {
                match error {
                    // Il messaggio è vuoto oppure contiene soltanto spazi.
                    MessageError::EmptyContent => {
                        Status::invalid_argument(
                            "Il messaggio non può essere vuoto"
                        )
                    }

                    // Si è verificato un errore durante l'accesso a PostgreSQL.
                    MessageError::Database(error) => {
                        eprintln!(
                            "Errore database durante l'invio del broadcast: {}",
                            error
                        );

                        Status::internal(
                            "Errore nell'invio del broadcast"
                        )
                    }

                    // Questo caso non dovrebbe verificarsi per un broadcast,
                    // perché non esiste un destinatario specifico.
                    MessageError::ReceiverNotFound => {
                        Status::internal(
                            "Errore inatteso nell'invio del broadcast"
                        )
                    }
                }
            })?;


        println!(
            "Broadcast inviato: {}",
            content
        );


        Ok(
            Response::new(
                Ack {
                    success: true,

                    message:
                        "Broadcast inviato correttamente"
                            .to_string(),
                }
            )
        )
    }
}