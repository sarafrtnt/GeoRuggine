use tonic::{Request, Response, Status};

use proto::georuggine::{
    Ack,
    GetMyMessagesRequest,
    MessageData,
    MessagesResponse,
    SendBroadcastMessageRequest,
    SendDirectMessageRequest,
    SendMessageToServerRequest,
};

use crate::models::message::Message;

use super::georuggine_controller::GeoRuggineController;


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
                Status::internal(
                    format!(
                        "Errore nel salvataggio del messaggio: {}",
                        error
                    )
                )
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
     * SERVER / ADMIN -> SINGOLO UTENTE
     */
    pub async fn handle_send_direct_message(
        &self,
        request: Request<SendDirectMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        /*
         * Per ora richiede semplicemente
         * un JWT valido.
         */
        let _requesting_user_id =
            self.get_user_id_from_request(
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
            .await
            .map_err(|error| {
                Status::internal(
                    format!(
                        "Errore nell'invio del messaggio diretto: {}",
                        error
                    )
                )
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
     * SERVER / ADMIN -> BROADCAST
     */
    pub async fn handle_send_broadcast_message(
        &self,
        request: Request<SendBroadcastMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        /*
         * Anche qui, per ora,
         * richiediamo un JWT valido.
         */
        let _requesting_user_id =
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
            .send_broadcast(
                content
            )
            .await
            .map_err(|error| {
                Status::internal(
                    format!(
                        "Errore nell'invio del broadcast: {}",
                        error
                    )
                )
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