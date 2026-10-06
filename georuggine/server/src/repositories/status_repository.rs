use chrono::{
    DateTime,
    Utc,
};
use sqlx::{
    PgPool,
    Postgres,
    Transaction,
};
use uuid::Uuid;

use crate::models::status_event::StatusEvent;


#[derive(Clone)]
pub struct StatusRepository {
    pool: PgPool,
}


impl StatusRepository {
    pub fn new(
        pool: PgPool,
    ) -> Self {
        Self {
            pool,
        }
    }


    /*
     * Salvataggio normale di uno status event.
     */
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
        .fetch_one(
            &self.pool
        )
        .await
    }


    /*
     * Versione utilizzata all'interno
     * della transaction del tracking.
     */
    pub async fn create_event_in_transaction(
        &self,
        transaction: &mut Transaction<'_, Postgres>,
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
        .fetch_one(
            &mut **transaction
        )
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
        .fetch_all(
            &self.pool
        )
        .await
    }


    pub async fn find_by_user_and_range(
        &self,
        user_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<StatusEvent>, sqlx::Error> {
        sqlx::query_as::<_, StatusEvent>(
            r#"
            SELECT
                s.id,
                s.trip_id,
                s.status,
                s.created_at
            FROM status_event s
            INNER JOIN trip t
                ON t.id = s.trip_id
            WHERE t.client_id = $1
              AND s.created_at >= $2
              AND s.created_at < $3
            ORDER BY s.created_at ASC
            "#,
        )
        .bind(user_id)
        .bind(start)
        .bind(end)
        .fetch_all(
            &self.pool
        )
        .await
    }
}