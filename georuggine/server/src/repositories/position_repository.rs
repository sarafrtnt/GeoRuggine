use sqlx::PgPool;
use uuid::Uuid;

use crate::models::position::Position;

#[derive(Clone)]
pub struct PositionRepository {
    pool: PgPool,
}

impl PositionRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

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
        .fetch_one(&self.pool)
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
        .fetch_all(&self.pool)
        .await
    }
}