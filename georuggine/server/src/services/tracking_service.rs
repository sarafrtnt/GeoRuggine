use sqlx::PgPool;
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
    pool: PgPool,

    position_repository:
        PositionRepository,

    status_repository:
        StatusRepository,
}


impl TrackingService {
    pub fn new(
        pool: PgPool,
        position_repository: PositionRepository,
        status_repository: StatusRepository,
    ) -> Self {
        Self {
            pool,
            position_repository,
            status_repository,
        }
    }


    /*
     * Salva una posizione indipendentemente
     * da uno status event.
     *
     * Rimane disponibile per eventuali
     * utilizzi che non richiedano una transaction
     * composta.
     */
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


    /*
     * Salva uno status event indipendentemente.
     *
     * Questo metodo rimane necessario
     * per il watchdog DISCONNECTED.
     */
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


    /*
     * Salvataggio atomico di un aggiornamento
     * di tracking.
     *
     * Vengono salvati nella stessa transaction:
     *
     * - la posizione;
     * - l'eventuale nuovo status.
     *
     * Se una delle due INSERT fallisce,
     * l'intera transaction viene annullata.
     */
    pub async fn save_tracking_update(
        &self,
        trip_id: Uuid,
        latitude: f64,
        longitude: f64,
        new_status: Option<&str>,
    ) -> Result<(), sqlx::Error> {
        let mut transaction =
            self.pool
                .begin()
                .await?;


        self.position_repository
            .create_position_in_transaction(
                &mut transaction,
                trip_id,
                latitude,
                longitude,
            )
            .await?;


        if let Some(
            status
        ) = new_status
        {
            self.status_repository
                .create_event_in_transaction(
                    &mut transaction,
                    trip_id,
                    status,
                )
                .await?;
        }


        transaction
            .commit()
            .await?;


        Ok(())
    }


    pub async fn get_positions(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<Position>, sqlx::Error> {
        self.position_repository
            .find_by_trip(
                trip_id
            )
            .await
    }


    pub async fn get_status_events(
        &self,
        trip_id: Uuid,
    ) -> Result<Vec<StatusEvent>, sqlx::Error> {
        self.status_repository
            .find_by_trip(
                trip_id
            )
            .await
    }
}