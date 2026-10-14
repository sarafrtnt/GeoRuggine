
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
     * Messaggio DRIVER -> server.
     *
     * sender_id = UUID del DRIVER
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
     * Messaggio diretto server -> DRIVER.
     *
     * sender_id = NULL
     * receiver_id = UUID del DRIVER
     * is_broadcast = false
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
     * Cronologia completa del singolo DRIVER.
     *
     * Comprende:
     * - messaggi diretti ricevuti;
     * - messaggi inviati al server;
     * - broadcast.
     *
     * Non espone messaggi privati di altri DRIVER.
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
               OR sender_id = $1
               OR is_broadcast = TRUE
            ORDER BY created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
    }


    /*
     * Archivio completo della messaggistica ADMIN.
     *
     * Comprende:
     * - messaggi DRIVER -> server;
     * - messaggi diretti server -> DRIVER;
     * - broadcast.
     *
     * La RPC che utilizza questo metodo
     * è protetta da require_admin().
     *
     * Manteniamo il nome del metodo per compatibilità
     * con MessageService e il controller esistenti.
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
            ORDER BY created_at ASC, id ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }
}
