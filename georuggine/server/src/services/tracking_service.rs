use uuid::Uuid;

use crate::{
    models::{
        position::Position,
        status_event::StatusEvent,
    },
    repositories::{
        position_repository::PositionRepository,
        status_repository::StatusRepository,
    },
};

#[derive(Clone)]
pub struct TrackingService {
    position_repository: PositionRepository,
    status_repository: StatusRepository,
}

impl TrackingService {
    pub fn new(
        position_repository: PositionRepository,
        status_repository: StatusRepository,
    ) -> Self {
        Self {
            position_repository,
            status_repository,
        }
    }

    pub async fn save_position(
        &self,
        trip_id: Uuid,
        latitude: f64,
        longitude: f64,
    ) -> Result<Position, sqlx::Error> {
        self.position_repository
            .create_position(
                trip_id,
                latitude,
                longitude,
            )
            .await
    }

    pub async fn save_status_event(
        &self,
        trip_id: Uuid,
        status: &str,
    ) -> Result<StatusEvent, sqlx::Error> {
        self.status_repository
            .create_event(
                trip_id,
                status,
            )
            .await
    }

    pub async fn get_positions(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<Position>, sqlx::Error> {
        self.position_repository
            .find_by_trip(trip_id)
            .await
    }

    pub async fn get_status_events(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<StatusEvent>, sqlx::Error> {
        self.status_repository
            .find_by_trip(trip_id)
            .await
    }
}