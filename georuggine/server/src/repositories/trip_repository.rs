use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::trip::Trip;


#[derive(Clone)]
pub struct TripRepository {
    pool: PgPool,
}


impl TripRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }


    pub async fn create_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Trip, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            INSERT INTO trip (client_id)
            VALUES ($1)
            RETURNING
                id,
                client_id,
                start_time,
                end_time
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
    }


    pub async fn end_trip(
        &self,
        trip_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            UPDATE trip
            SET end_time = NOW()
            WHERE id = $1
              AND end_time IS NULL
            RETURNING
                id,
                client_id,
                start_time,
                end_time
            "#,
        )
        .bind(trip_id)
        .fetch_optional(&self.pool)
        .await
    }


    pub async fn find_by_user_and_range(
        &self,
        user_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<Trip>, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            SELECT
                id,
                client_id,
                start_time,
                end_time
            FROM trip
            WHERE client_id = $1
              AND start_time < $3
              AND (
                  end_time IS NULL
                  OR end_time >= $2
              )
            ORDER BY start_time ASC
            "#,
        )
        .bind(user_id)
        .bind(start)
        .bind(end)
        .fetch_all(&self.pool)
        .await
    }
}