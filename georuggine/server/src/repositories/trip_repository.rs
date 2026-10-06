use chrono::{
    DateTime,
    Utc,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::models::trip::Trip;


#[derive(Clone)]
pub struct TripRepository {
    pool: PgPool,
}


impl TripRepository {
    pub fn new(
        pool: PgPool,
    ) -> Self {
        Self {
            pool,
        }
    }


    /*
     * Crea un nuovo trip per l'utente.
     *
     * Se esiste già un trip aperto per lo stesso utente,
     * PostgreSQL non genera un errore: grazie a
     * ON CONFLICT ... DO NOTHING l'INSERT non viene eseguito
     * e viene restituito None.
     *
     * Restituisce:
     * - Some(trip) se questa richiesta ha creato il trip;
     * - None se esiste già un trip aperto.
     */
    pub async fn create_trip(
        &self,
        client_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            INSERT INTO trip (
                client_id
            )
            VALUES ($1)
            ON CONFLICT (client_id)
            WHERE end_time IS NULL
            DO NOTHING
            RETURNING
                id,
                client_id,
                start_time,
                end_time
            "#,
        )
        .bind(client_id)
        .fetch_optional(
            &self.pool
        )
        .await
    }


    /*
     * Cerca l'eventuale trip ancora aperto
     * per uno specifico utente.
     *
     * Il risultato può essere al massimo uno,
     * grazie all'indice UNIQUE parziale:
     *
     * idx_one_open_trip_per_user
     */
    pub async fn find_active_by_user(
        &self,
        client_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            SELECT
                id,
                client_id,
                start_time,
                end_time
            FROM trip
            WHERE client_id = $1
              AND end_time IS NULL
            LIMIT 1
            "#,
        )
        .bind(client_id)
        .fetch_optional(
            &self.pool
        )
        .await
    }


    /*
     * Chiude un trip ancora aperto.
     *
     * Il trip viene chiuso solamente se:
     *
     * - esiste;
     * - appartiene all'utente indicato;
     * - non è già stato terminato.
     *
     * Se una di queste condizioni non è verificata,
     * viene restituito None.
     */
    pub async fn end_trip(
        &self,
        trip_id: Uuid,
        client_id: Uuid,
    ) -> Result<Option<Trip>, sqlx::Error> {
        sqlx::query_as::<_, Trip>(
            r#"
            UPDATE trip
            SET end_time = NOW()
            WHERE id = $1
              AND client_id = $2
              AND end_time IS NULL
            RETURNING
                id,
                client_id,
                start_time,
                end_time
            "#,
        )
        .bind(trip_id)
        .bind(client_id)
        .fetch_optional(
            &self.pool
        )
        .await
    }


    /*
     * Restituisce tutti i trip dell'utente
     * che intersecano l'intervallo temporale
     * richiesto.
     */
    pub async fn find_by_user_and_range(
        &self,
        client_id: Uuid,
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
        .bind(client_id)
        .bind(start)
        .bind(end)
        .fetch_all(
            &self.pool
        )
        .await
    }
}