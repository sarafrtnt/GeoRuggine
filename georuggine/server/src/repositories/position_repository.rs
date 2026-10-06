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

use crate::models::position::Position;


#[derive(Clone)]
pub struct PositionRepository {
    pool: PgPool,
}


impl PositionRepository {
    pub fn new(
        pool: PgPool,
    ) -> Self {
        Self {
            pool,
        }
    }


    /*
     * Salvataggio normale di una posizione.
     */
    pub async fn create_position(
        &self,
        trip_id: Uuid,
        latitude: f64,
        longitude: f64,
    ) -> Result<Position, sqlx::Error> {
        sqlx::query_as::<_, Position>(
            r#"
            INSERT INTO user_positions (
                trip_id,
                latitude,
                longitude
            )
            VALUES ($1, $2, $3)
            RETURNING
                id,
                trip_id,
                latitude,
                longitude,
                created_at
            "#,
        )
        .bind(trip_id)
        .bind(latitude)
        .bind(longitude)
        .fetch_one(
            &self.pool
        )
        .await
    }


    /*
     * Versione utilizzata quando il salvataggio
     * deve partecipare a una transaction SQLx.
     *
     * In questo modo posizione e status_event
     * possono essere salvati atomicamente.
     */
    pub async fn create_position_in_transaction(
        &self,
        transaction: &mut Transaction<'_, Postgres>,
        trip_id: Uuid,
        latitude: f64,
        longitude: f64,
    ) -> Result<Position, sqlx::Error> {
        sqlx::query_as::<_, Position>(
            r#"
            INSERT INTO user_positions (
                trip_id,
                latitude,
                longitude
            )
            VALUES ($1, $2, $3)
            RETURNING
                id,
                trip_id,
                latitude,
                longitude,
                created_at
            "#,
        )
        .bind(trip_id)
        .bind(latitude)
        .bind(longitude)
        .fetch_one(
            &mut **transaction
        )
        .await
    }


    pub async fn find_by_trip(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<Position>, sqlx::Error> {
        sqlx::query_as::<_, Position>(
            r#"
            SELECT
                id,
                trip_id,
                latitude,
                longitude,
                created_at
            FROM user_positions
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
    ) -> Result<Vec<Position>, sqlx::Error> {
        sqlx::query_as::<_, Position>(
            r#"
            SELECT
                p.id,
                p.trip_id,
                p.latitude,
                p.longitude,
                p.created_at
            FROM user_positions p
            INNER JOIN trip t
                ON t.id = p.trip_id
            WHERE t.client_id = $1
              AND p.created_at >= $2
              AND p.created_at < $3
            ORDER BY p.created_at ASC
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