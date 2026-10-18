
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


    /*
     * Crea un nuovo viaggio per l'utente.
     *
     * L'indice UNIQUE parziale di PostgreSQL
     * impedisce di avere due viaggi aperti
     * contemporaneamente per lo stesso utente.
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
        .fetch_optional(&self.pool)
        .await
    }


    /*
     * Recupera il viaggio eventualmente aperto
     * per uno specifico utente.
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
        .fetch_optional(&self.pool)
        .await
    }


    /*
     * Termina un viaggio ancora aperto.
     *
     * La chiusura è consentita soltanto
     * al proprietario del viaggio.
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
        .fetch_optional(&self.pool)
        .await
    }


    /*
     * Restituisce i viaggi che intersecano
     * un intervallo temporale.
     *
     * Metodo già utilizzato dalle statistiche:
     * rimane invariato.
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
        .fetch_all(&self.pool)
        .await
    }


    /*
     * STORICO VIAGGI - ELENCO
     *
     * Restituisce esclusivamente i viaggi
     * CONCLUSI dell'utente specificato.
     *
     * - end_time IS NOT NULL: viaggio concluso.
     * - client_id: isolamento dei dati per utente.
     * - ORDER BY: dal più recente.
     * - LIMIT/OFFSET: paginazione.
     *
     * La seconda chiave di ordinamento, id,
     * rende deterministico l'ordine anche
     * in presenza di timestamp identici.
     */
    pub async fn find_completed_by_user(
        &self,
        client_id: Uuid,
        limit: i64,
        offset: i64,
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
              AND end_time IS NOT NULL
            ORDER BY start_time DESC, id DESC
            LIMIT $2
            OFFSET $3
            "#,
        )
        .bind(client_id)
        .bind(limit.clamp(1, 50))
        .bind(offset.max(0))
        .fetch_all(&self.pool)
        .await
    }


    /*
     * STORICO VIAGGI - CONTEGGIO
     *
     * Permette al client di sapere quanti
     * viaggi conclusi esistono in totale.
     *
     * Utile per implementare correttamente
     * la paginazione nel frontend.
     */
    pub async fn count_completed_by_user(
        &self,
        client_id: Uuid,
    ) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar::<_, i64>(
            r#"
            SELECT COUNT(*)
            FROM trip
            WHERE client_id = $1
              AND end_time IS NOT NULL
            "#,
        )
        .bind(client_id)
        .fetch_one(&self.pool)
        .await
    }


    /*
     * STORICO VIAGGI - DETTAGLIO
     *
     * Cerca uno specifico viaggio concluso,
     * controllando direttamente nella query
     * che appartenga all'utente richiedente.
     *
     * Non è sufficiente conoscere il trip_id
     * di un altro utente per leggerne i dati.
     *
     * None significa:
     * - viaggio inesistente;
     * - viaggio non concluso;
     * - viaggio appartenente a un altro utente.
     */
    pub async fn find_completed_by_id_and_user(
        &self,
        trip_id: Uuid,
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
            WHERE id = $1
              AND client_id = $2
              AND end_time IS NOT NULL
            LIMIT 1
            "#,
        )
        .bind(trip_id)
        .bind(client_id)
        .fetch_optional(&self.pool)
        .await
    }
}
