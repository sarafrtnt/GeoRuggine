use uuid::Uuid;

use crate::{
    models::message::Message,
    repositories::message_repository::MessageRepository,
};

#[derive(Clone)]
pub struct MessageService {
    message_repository: MessageRepository,
}

impl MessageService {
    pub fn new(
        message_repository: MessageRepository,
    ) -> Self {
        Self {
            message_repository,
        }
    }


    pub async fn send_user_to_server(
        &self,
        sender_id: Uuid,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        self.message_repository
            .create_user_to_server_message(
                sender_id,
                content,
            )
            .await
    }


    pub async fn send_direct(
        &self,
        receiver_id: Uuid,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        self.message_repository
            .create_direct_message(
                receiver_id,
                content,
            )
            .await
    }


    pub async fn send_broadcast(
        &self,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        self.message_repository
            .create_broadcast_message(
                content,
            )
            .await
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