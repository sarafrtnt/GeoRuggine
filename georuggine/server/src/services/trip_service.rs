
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
     * Recupera l'eventuale viaggio ancora
     * attivo per l'utente.
     */
    pub async fn get_active_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .find_active_by_user(user_id)
            .await
    }


    /*
     * Crea un nuovo viaggio.
     *
     * La protezione contro viaggi aperti
     * duplicati rimane nel database.
     */
    pub async fn start_trip(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .create_trip(user_id)
            .await
    }


    /*
     * Termina un viaggio di proprietà
     * dell'utente indicato.
     */
    pub async fn end_trip(
        &self,
        trip_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .end_trip(trip_id, user_id)
            .await
    }


    /*
     * STORICO - ELENCO
     *
     * Recupera i viaggi conclusi con
     * una paginazione limitata.
     */
    pub async fn get_completed_trips(
        &self,
        user_id: Uuid,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Trip>, sqlx::Error> {
        self.trip_repository
            .find_completed_by_user(
                user_id,
                limit,
                offset,
            )
            .await
    }


    /*
     * STORICO - CONTEGGIO
     *
     * Restituisce il numero totale
     * di viaggi conclusi dell'utente.
     */
    pub async fn count_completed_trips(
        &self,
        user_id: Uuid,
    ) -> Result<i64, sqlx::Error> {
        self.trip_repository
            .count_completed_by_user(user_id)
            .await
    }


    /*
     * STORICO - DETTAGLIO
     *
     * Restituisce un viaggio concluso soltanto
     * se appartiene all'utente indicato.
     */
    pub async fn get_completed_trip(
        &self,
        trip_id: Uuid,
        user_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        self.trip_repository
            .find_completed_by_id_and_user(
                trip_id,
                user_id,
            )
            .await
    }
}
