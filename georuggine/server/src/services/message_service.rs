use uuid::Uuid;
use tokio::sync::broadcast;

use crate::{
    models::message::Message,
    repositories::{
        message_repository::MessageRepository,
        user_repository::UserRepository,
    },
};


/*
 * Errori applicativi della messaggistica.
 *
 * Distinguiamo gli errori di validazione
 * dagli errori del database PostgreSQL.
 */
#[derive(Debug)]
pub enum MessageError {
    ReceiverNotFound,
    EmptyContent,
    Database(sqlx::Error),
}


#[derive(Clone)]
pub struct MessageService {
    message_repository: MessageRepository,  //posso accedere ai messaggi tramite il repository
    user_repository: UserRepository,    // posso accedere agli utenti tramite il repository per vedere il destinatario del messaggio
    message_sender: broadcast::Sender<Message>, // message_sender sarà il canale attraverso cui MessageService notificherà i messaggi ai client collegati
}

impl MessageService {
    pub fn new(
        message_repository: MessageRepository,
        user_repository: UserRepository,
    ) -> Self {
        //creazione di un canale Tokio broadcast con una capacità di 100 messaggi
        let (message_sender, _) = broadcast::channel(100);

        Self {
            message_repository,
            user_repository,
            message_sender,
        }
    }

    /*
    * Crea un nuovo ricevitore per i messaggi
    * pubblicati sul canale broadcast.
    */
    pub fn subscribe(&self) -> broadcast::Receiver<Message> {
        self.message_sender.subscribe()
    }

    pub async fn send_user_to_server(
        &self,
        sender_id: Uuid,
        content: &str,
    ) -> Result<Message, MessageError> {

        // Elimina gli spazi all'inizio e alla fine del messaggio.
        let content = content.trim();

        // Impedisce l'invio di messaggi vuoti o composti solo da spazi.
        if content.is_empty() {
            return Err(MessageError::EmptyContent);
        }

        // Salva il messaggio in PostgreSQL.
        let message = self.message_repository
            .create_user_to_server_message(sender_id, content)
            .await
            .map_err(MessageError::Database)?;

        // Pubblica il messaggio sul canale Tokio broadcast,
        // così gli amministratori sottoscritti possono riceverlo.
        let _ = self.message_sender.send(message.clone());

        Ok(message)
    }


    pub async fn send_direct(
        &self,
        receiver_id: Uuid,
        content: &str,
    ) -> Result<Message, MessageError> {

        // Elimina eventuali spazi all'inizio e alla fine del messaggio.
        let content = content.trim();

        // Impedisce l'invio di messaggi vuoti o composti solo da spazi.
        if content.is_empty() {
            return Err(MessageError::EmptyContent);
        }

        //ricerca del destinatario del messaggio tramite il repository degli utenti
        let receiver = self.user_repository
        .find_by_id(receiver_id)
        .await
        .map_err(MessageError::Database)?;

        //impedisco l'invio di un messaggio ad un destinatario inesistente, restituisco un errore
        if receiver.is_none() {
            return Err(MessageError::ReceiverNotFound);
        }


        // Salva il messaggio nel database
        let message = self.message_repository
            .create_direct_message(receiver_id, content)
            .await
            .map_err(MessageError::Database)?;

        // Notifica i client connessi
        let _ = self.message_sender.send(message.clone());

        Ok(message)
    }


    pub async fn send_broadcast(
        &self,
        content: &str,
    ) -> Result<Message, MessageError> {

        // Elimina gli spazi all'inizio e alla fine del messaggio.
        let content = content.trim();

        // Impedisce l'invio di broadcast vuoti o composti solo da spazi.
        if content.is_empty() {
            return Err(MessageError::EmptyContent);
        }

        // Salva il messaggio in PostgreSQL.
        let message = self.message_repository
            .create_broadcast_message(content)
            .await
            .map_err(MessageError::Database)?;

        // Notifica i client connessi tramite il canale Tokio.
        let _ = self.message_sender.send(message.clone());

        Ok(message)
    }


    pub async fn get_user_messages(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<Message>, sqlx::Error> {
        self.message_repository
            .find_for_user(user_id)
            .await
    }


    pub async fn get_messages_to_server(
        &self,
    ) -> Result<Vec<Message>, sqlx::Error> {
        self.message_repository
            .find_messages_to_server()
            .await
    }
}