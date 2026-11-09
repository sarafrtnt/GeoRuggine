use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct StatusEvent {
    pub id: Uuid,
    pub trip_id: Uuid,
    pub status: String,
    pub created_at: DateTime<Utc>,
}
