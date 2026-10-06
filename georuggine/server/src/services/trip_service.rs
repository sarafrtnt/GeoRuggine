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
    pub fn new(
        trip_repository: TripRepository,
    ) -> Self {
        Self {
            trip_repository,
        }
    }

    /*
     * Cerca l'eventuale trip ancora attivo
     * per l'utente indicato.
     *
     * Questo metodo permette di recuperare
     * un trip persistito nel database anche
     * dopo un riavvio del server.
     */
    pub async fn get_active_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .find_active_by_user(
                user_id
            )
            .await
    }

    /*
     * Crea un nuovo trip per l'utente indicato.
     *
     * La verifica dell'eventuale trip già attivo
     * viene effettuata prima tramite il database
     * dal controller.
     *
     * PostgreSQL mantiene comunque una seconda
     * protezione tramite l'indice UNIQUE parziale
     * sul trip aperto.
     */
    pub async fn start_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .create_trip(
                user_id
            )
            .await
    }

    /*
     * Termina un trip.
     *
     * Il trip viene chiuso soltanto se appartiene
     * all'utente indicato.
     *
     * Restituisce:
     * - Some(trip) se il trip è stato chiuso correttamente;
     * - None se non esiste, appartiene a un altro utente
     *   oppure era già stato terminato.
     */
    pub async fn end_trip(
        &self,
        trip_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .end_trip(
                trip_id,
                user_id,
            )
            .await
    }
}