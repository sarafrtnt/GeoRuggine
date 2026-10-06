use std::collections::HashMap;

use chrono::{
    DateTime,
    Datelike,
    Duration,
    TimeZone,
    Utc,
};
use uuid::Uuid;

use crate::{
    domain::stats::{
        average_speed_kmh,
        total_distance_km,
        MovementStats,
        PositionSample,
        TimeRange,
    },
    models::{
        position::Position,
        status_event::StatusEvent,
        trip::Trip,
    },
    repositories::{
        position_repository::PositionRepository,
        status_repository::StatusRepository,
        trip_repository::TripRepository,
    },
};


#[derive(Debug, Clone)]
pub struct MovementAnalysis {
    /*
     * Dati numerici richiesti:
     * - distanza;
     * - velocità media;
     * - durata movimento;
     * - durata pause.
     */
    pub stats: MovementStats,

    /*
     * Manteniamo anche le posizioni originali,
     * così più avanti il controller può restituire
     * il tragitto percorso al client.
     */
    pub trajectory: Vec<Position>,
}


#[derive(Clone)]
pub struct StatsService {
    trip_repository: TripRepository,
    position_repository: PositionRepository,
    status_repository: StatusRepository,
}


impl StatsService {
    pub fn new(
        trip_repository: TripRepository,
        position_repository: PositionRepository,
        status_repository: StatusRepository,
    ) -> Self {
        Self {
            trip_repository,
            position_repository,
            status_repository,
        }
    }


    /*
     * Entry point principale.
     *
     * Calcola le statistiche per:
     * - giorno corrente;
     * - settimana corrente;
     * - mese corrente.
     */
    pub async fn get_user_stats(
        &self,
        user_id: Uuid,
        range: TimeRange,
    ) -> Result<MovementAnalysis, sqlx::Error> {
        let (start, end) =
            Self::range_bounds(range);

        self.get_user_stats_between(
            user_id,
            start,
            end,
        )
        .await
    }


    /*
     * Versione generale.
     *
     * Anche se per ora esponiamo Day/Week/Month,
     * tenere questa funzione rende il service
     * facilmente estendibile ad altri intervalli.
     */
    pub async fn get_user_stats_between(
        &self,
        user_id: Uuid,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<MovementAnalysis, sqlx::Error> {
        /*
         * Recuperiamo i trip che intersecano
         * l'intervallo richiesto.
         */
        let trips =
            self.trip_repository
                .find_by_user_and_range(
                    user_id,
                    start,
                    end,
                )
                .await?;


        /*
         * Recuperiamo tutte le posizioni dell'utente
         * nell'intervallo.
         */
        let positions =
            self.position_repository
                .find_by_user_and_range(
                    user_id,
                    start,
                    end,
                )
                .await?;


        /*
         * La distanza NON deve essere calcolata
         * collegando l'ultima posizione di un trip
         * con la prima del trip successivo.
         *
         * Per questo raggruppiamo prima per trip_id.
         */
        let total_distance =
            Self::calculate_total_distance(
                &positions
            );


        /*
         * Movimento e pause vengono ricavati
         * dalla sequenza degli status_event.
         */
        let (
            movement_duration_secs,
            pause_duration_secs,
        ) =
            self.calculate_durations(
                &trips,
                start,
                end,
            )
            .await?;


        let average_speed =
            average_speed_kmh(
                total_distance,
                movement_duration_secs,
            );


        let stats =
            MovementStats {
                total_distance_km:
                    total_distance,

                average_speed_kmh:
                    average_speed,

                movement_duration_secs,

                pause_duration_secs,
            };


        Ok(
            MovementAnalysis {
                stats,
                trajectory: positions,
            }
        )
    }


    /*
     * Calcola l'inizio e la fine
     * dell'intervallo richiesto.
     *
     * Per ora usiamo UTC, coerentemente con
     * i TIMESTAMPTZ memorizzati in PostgreSQL.
     */
    fn range_bounds(
        range: TimeRange,
    ) -> (
        DateTime<Utc>,
        DateTime<Utc>,
    ) {
        let now =
            Utc::now();


        let today_start =
            Utc
                .with_ymd_and_hms(
                    now.year(),
                    now.month(),
                    now.day(),
                    0,
                    0,
                    0,
                )
                .single()
                .expect(
                    "Data UTC valida"
                );


        match range {
            /*
             * Giorno corrente.
             */
            TimeRange::Day => {
                (
                    today_start,
                    today_start
                        + Duration::days(1),
                )
            }


            /*
             * Settimana corrente.
             *
             * Consideriamo lunedì
             * come primo giorno.
             */
            TimeRange::Week => {
                let days_from_monday =
                    now
                        .weekday()
                        .num_days_from_monday()
                        as i64;

                let week_start =
                    today_start
                        - Duration::days(
                            days_from_monday
                        );

                (
                    week_start,
                    week_start
                        + Duration::days(7),
                )
            }


            /*
             * Mese corrente.
             */
            TimeRange::Month => {
                let month_start =
                    Utc
                        .with_ymd_and_hms(
                            now.year(),
                            now.month(),
                            1,
                            0,
                            0,
                            0,
                        )
                        .single()
                        .expect(
                            "Data UTC valida"
                        );


                let (
                    next_year,
                    next_month,
                ) =
                    if now.month() == 12 {
                        (
                            now.year() + 1,
                            1,
                        )
                    } else {
                        (
                            now.year(),
                            now.month() + 1,
                        )
                    };


                let next_month_start =
                    Utc
                        .with_ymd_and_hms(
                            next_year,
                            next_month,
                            1,
                            0,
                            0,
                            0,
                        )
                        .single()
                        .expect(
                            "Data UTC valida"
                        );


                (
                    month_start,
                    next_month_start,
                )
            }
        }
    }


    /*
     * Calcola la distanza totale senza
     * collegare tra loro trip differenti.
     */
    fn calculate_total_distance(
        positions: &[Position],
    ) -> f64 {
        let mut positions_by_trip:
            HashMap<
                Uuid,
                Vec<PositionSample>,
            > =
            HashMap::new();


        for position in positions {
            positions_by_trip
                .entry(
                    position.trip_id
                )
                .or_default()
                .push(
                    PositionSample {
                        lat:
                            position.latitude,

                        long:
                            position.longitude,

                        timestamp:
                            position
                                .created_at
                                .timestamp(),
                    }
                );
        }


        positions_by_trip
            .values()
            .map(|trip_positions| {
                total_distance_km(
                    trip_positions
                )
            })
            .sum()
    }


    /*
     * Calcola movimento e pause
     * per tutti i trip che intersecano
     * l'intervallo.
     */
    async fn calculate_durations(
        &self,
        trips: &[Trip],
        range_start: DateTime<Utc>,
        range_end: DateTime<Utc>,
    ) -> Result<
        (u64, u64),
        sqlx::Error,
    > {
        let mut total_movement_secs =
            0_u64;

        let mut total_pause_secs =
            0_u64;

        let now =
            Utc::now();


        for trip in trips {
            /*
             * Intersezione:
             *
             * [trip] ∩ [range]
             */
            let effective_start =
                if trip.start_time
                    > range_start
                {
                    trip.start_time
                } else {
                    range_start
                };


            let trip_end =
                trip.end_time
                    .unwrap_or(now);


            let effective_end =
                if trip_end < range_end {
                    trip_end
                } else {
                    range_end
                };


            if effective_end
                <= effective_start
            {
                continue;
            }


            /*
             * Recuperiamo TUTTI gli eventi
             * del trip, non soltanto quelli
             * dentro il range.
             *
             * Questo è importante per sapere
             * quale stato era già attivo
             * all'inizio dell'intervallo.
             */
            let events =
                self.status_repository
                    .find_by_trip(
                        trip.id
                    )
                    .await?;


            let (
                movement_secs,
                pause_secs,
            ) =
                Self::calculate_trip_durations(
                    &events,
                    effective_start,
                    effective_end,
                );


            total_movement_secs +=
                movement_secs;

            total_pause_secs +=
                pause_secs;
        }


        Ok((
            total_movement_secs,
            total_pause_secs,
        ))
    }


    /*
     * Calcola le durate all'interno
     * di un singolo trip.
     */
    fn calculate_trip_durations(
        events: &[StatusEvent],
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> (u64, u64) {
        /*
         * Prima di ricevere la prima posizione
         * consideriamo l'utente DISCONNECTED.
         *
         * È coerente con la macchina a stati:
         * il nuovo utente nasce DISCONNECTED.
         */
        let mut current_status =
            "DISCONNECTED".to_string();


        /*
         * Cerchiamo l'ultimo stato noto
         * prima dell'inizio dell'intervallo.
         */
        for event in events {
            if event.created_at <= start {
                current_status =
                    event.status.clone();
            } else {
                break;
            }
        }


        let mut cursor =
            start;

        let mut movement_secs =
            0_u64;

        let mut pause_secs =
            0_u64;


        /*
         * Elaboriamo le transizioni comprese
         * nell'intervallo.
         */
        for event in events {
            if event.created_at <= start {
                continue;
            }

            if event.created_at >= end {
                break;
            }


            let duration =
                event
                    .created_at
                    .signed_duration_since(
                        cursor
                    )
                    .num_seconds()
                    .max(0)
                    as u64;


            Self::add_duration(
                &current_status,
                duration,
                &mut movement_secs,
                &mut pause_secs,
            );


            /*
             * Da questo istante in poi
             * vale il nuovo stato.
             */
            current_status =
                event.status.clone();

            cursor =
                event.created_at;
        }


        /*
         * Ultimo intervallo:
         * dall'ultima transizione fino
         * alla fine del periodo analizzato.
         */
        let final_duration =
            end
                .signed_duration_since(
                    cursor
                )
                .num_seconds()
                .max(0)
                as u64;


        Self::add_duration(
            &current_status,
            final_duration,
            &mut movement_secs,
            &mut pause_secs,
        );


        (
            movement_secs,
            pause_secs,
        )
    }


    /*
     * Somma la durata soltanto agli stati
     * che ci interessano.
     *
     * DISCONNECTED non viene contato
     * né come movimento né come pausa.
     */
    fn add_duration(
        status: &str,
        duration_secs: u64,
        movement_secs: &mut u64,
        pause_secs: &mut u64,
    ) {
        match status
            .to_ascii_uppercase()
            .as_str()
        {
            "MOVING" => {
                *movement_secs +=
                    duration_secs;
            }

            "STOPPED" => {
                *pause_secs +=
                    duration_secs;
            }

            /*
             * DISCONNECTED
             * o eventuali valori sconosciuti.
             */
            _ => {}
        }
    }
}