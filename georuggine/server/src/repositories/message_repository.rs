use sqlx::PgPool;
use uuid::Uuid;

use crate::models::message::Message;

#[derive(Clone)]
pub struct MessageRepository {
    pool: PgPool,
}

impl MessageRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }


    /*
     * Messaggio inviato da un utente al server.
     *
     * receiver_id = NULL
     * is_broadcast = false
     */
    pub async fn create_user_to_server_message(
        &self,
        sender_id: Uuid,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        sqlx::query_as::<_, Message>(
            r#"
            INSERT INTO message (
                sender_id,
                receiver_id,
                content,
                is_broadcast
            )
            VALUES ($1, NULL, $2, FALSE)
            RETURNING
                id,
                sender_id,
                receiver_id,
                content,
                is_broadcast,
                created_at
            "#,
        )
        .bind(sender_id)
        .bind(content)
        .fetch_one(&self.pool)
        .await
    }


    /*
     * Messaggio diretto dal server
     * verso un singolo utente.
     *
     * sender_id = NULL
     */
    pub async fn create_direct_message(
        &self,
        receiver_id: Uuid,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        sqlx::query_as::<_, Message>(
            r#"
            INSERT INTO message (
                sender_id,
                receiver_id,
                content,
                is_broadcast
            )
            VALUES (NULL, $1, $2, FALSE)
            RETURNING
                id,
                sender_id,
                receiver_id,
                content,
                is_broadcast,
                created_at
            "#,
        )
        .bind(receiver_id)
        .bind(content)
        .fetch_one(&self.pool)
        .await
    }


    /*
     * Broadcast server -> tutti.
     *
     * sender_id = NULL
     * receiver_id = NULL
     * is_broadcast = true
     */
    pub async fn create_broadcast_message(
        &self,
        content: &str,
    ) -> Result<Message, sqlx::Error> {
        sqlx::query_as::<_, Message>(
            r#"
            INSERT INTO message (
                sender_id,
                receiver_id,
                content,
                is_broadcast
            )
            VALUES (NULL, NULL, $1, TRUE)
            RETURNING
                id,
                sender_id,
                receiver_id,
                content,
                is_broadcast,
                created_at
            "#,
        )
        .bind(content)
        .fetch_one(&self.pool)
        .await
    }


    /*
     * Recupera i messaggi destinati a un utente:
     *
     * - messaggi diretti;
     * - broadcast.
     */
    pub async fn find_for_user(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<Message>, sqlx::Error> {
        sqlx::query_as::<_, Message>(
            r#"
            SELECT
                id,
                sender_id,
                receiver_id,
                content,
                is_broadcast,
                created_at
            FROM message
            WHERE receiver_id = $1
               OR is_broadcast = TRUE
            ORDER BY created_at ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
    }


    /*
     * Messaggi inviati dagli utenti al server.
     */
    pub async fn find_messages_to_server(
        &self,
    ) -> Result<Vec<Message>, sqlx::Error> {
        sqlx::query_as::<_, Message>(
            r#"
            SELECT
                id,
                sender_id,
                receiver_id,
                content,
                is_broadcast,
                created_at
            FROM message
            WHERE sender_id IS NOT NULL
              AND receiver_id IS NULL
              AND is_broadcast = FALSE
            ORDER BY created_at ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }
}