use uuid::Uuid;

use crate::{
    models::trip::Trip,
    repositories::trip_repository::TripRepository,
};

#[derive(Clone)]
pub struct TripService {
    trip_repository: TripRepository,
}

impl TripService {
    pub fn new(trip_repository: TripRepository) -> Self {
        Self { trip_repository }
    }

    /*
     * Crea un nuovo trip per l'utente indicato.
     *
     * La verifica che l'utente non abbia già un trip attivo
     * continuerà a essere gestita dallo stato runtime del server.
     */
    pub async fn start_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Trip, sqlx::Error> {
        self.trip_repository
            .create_trip(user_id)
            .await
    }

    /*
     * Termina un trip.
     *
     * Restituisce:
     * - Some(trip) se il trip è stato chiuso correttamente;
     * - None se non esiste oppure era già stato terminato.
     */
    pub async fn end_trip(
        &self,
        trip_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .end_trip(trip_id)
            .await
    }
}