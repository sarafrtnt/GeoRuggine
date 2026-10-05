use sqlx::PgPool;
use uuid::Uuid;

use crate::models::status_event::StatusEvent;

#[derive(Clone)]
pub struct StatusRepository {
    pool: PgPool,
}

impl StatusRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_event(
        &self,
        trip_id: Uuid,
        status: &str,
    ) -> Result<StatusEvent, sqlx::Error> {
        sqlx::query_as::<_, StatusEvent>(
            r#"
            INSERT INTO status_event (
                trip_id,
                status
            )
            VALUES ($1, $2)
            RETURNING
                id,
                trip_id,
                status,
                created_at
            "#,
        )
        .bind(trip_id)
        .bind(status)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn find_by_trip(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<StatusEvent>, sqlx::Error> {
        sqlx::query_as::<_, StatusEvent>(
            r#"
            SELECT
                id,
                trip_id,
                status,
                created_at
            FROM status_event
            WHERE trip_id = $1
            ORDER BY created_at ASC
            "#,
        )
        .bind(trip_id)
        .fetch_all(&self.pool)
        .await
    }
}