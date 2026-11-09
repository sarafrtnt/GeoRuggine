use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use uuid::Uuid;

use crate::{
    domain::stats::{
        MovementStats, PositionSample, TimeRange, average_speed_kmh,
    },
    models::{position::Position, status_event::StatusEvent, trip::Trip},
    repositories::{
        position_repository::PositionRepository, status_repository::StatusRepository,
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
        let (start, end) = Self::range_bounds(range);

        self.get_user_stats_between(user_id, start, end).await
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
        let trips = self
            .trip_repository
            .find_by_user_and_range(user_id, start, end)
            .await?;

        /*
         * Recuperiamo tutte le posizioni dell'utente
         * nell'intervallo.
         */
        let positions = self
            .position_repository
            .find_by_user_and_range(user_id, start, end)
            .await?;

        /*
         * La distanza NON deve essere calcolata
         * collegando l'ultima posizione di un trip
         * con la prima del trip successivo.
         *
         * Per questo raggruppiamo prima per trip_id.
         */
        // Le posizioni nel range sono usate per la traiettoria mostrata al client.
        // Per la distanza recuperiamo anche i campioni immediatamente ai lati
        // dei confini temporali: un tratto che attraversa la mezzanotte non
        // deve scomparire dal totale del giorno.
        let mut total_distance = 0.0;
        for trip in &trips {
            let trip_positions = self.position_repository.find_by_trip(trip.id).await?;
            total_distance += Self::calculate_trip_distance_between(
                &trip_positions,
                start.max(trip.start_time),
                end.min(trip.end_time.unwrap_or_else(Utc::now)),
            );
        }

        /*
         * Movimento e pause vengono ricavati
         * dalla sequenza degli status_event.
         */
        let (movement_duration_secs, pause_duration_secs) =
            self.calculate_durations(&trips, start, end).await?;

        let average_speed = average_speed_kmh(total_distance, movement_duration_secs);

        let stats = MovementStats {
            total_distance_km: total_distance,

            average_speed_kmh: average_speed,

            movement_duration_secs,

            pause_duration_secs,
        };

        Ok(MovementAnalysis {
            stats,
            trajectory: positions,
        })
    }

    /*
     * Calcola l'inizio e la fine
     * dell'intervallo richiesto.
     *
     * Per ora usiamo UTC, coerentemente con
     * i TIMESTAMPTZ memorizzati in PostgreSQL.
     */
    fn range_bounds(range: TimeRange) -> (DateTime<Utc>, DateTime<Utc>) {
        let now = Utc::now();

        let today_start = Utc
            .with_ymd_and_hms(now.year(), now.month(), now.day(), 0, 0, 0)
            .single()
            .expect("Data UTC valida");

        match range {
            /*
             * Giorno corrente.
             */
            TimeRange::Day => (today_start, today_start + Duration::days(1)),

            /*
             * Settimana corrente.
             *
             * Consideriamo lunedì
             * come primo giorno.
             */
            TimeRange::Week => {
                let days_from_monday = now.weekday().num_days_from_monday() as i64;

                let week_start = today_start - Duration::days(days_from_monday);

                (week_start, week_start + Duration::days(7))
            }

            /*
             * Mese corrente.
             */
            TimeRange::Month => {
                let month_start = Utc
                    .with_ymd_and_hms(now.year(), now.month(), 1, 0, 0, 0)
                    .single()
                    .expect("Data UTC valida");

                let (next_year, next_month) = if now.month() == 12 {
                    (now.year() + 1, 1)
                } else {
                    (now.year(), now.month() + 1)
                };

                let next_month_start = Utc
                    .with_ymd_and_hms(next_year, next_month, 1, 0, 0, 0)
                    .single()
                    .expect("Data UTC valida");

                (month_start, next_month_start)
            }
        }
    }

    /*
     * Calcola la distanza relativa a una finestra temporale per un solo trip.
     *
     * Ogni segmento tra due campioni e' distribuito proporzionalmente al
     * tempo di sovrapposizione con la finestra [start, end). Questa e' una
     * stima lineare: non inventiamo nuove coordinate e la somma di due giorni
     * contigui coincide con quella del periodo complessivo.
     *
     * Non colleghiamo mai le posizioni di trip differenti. Campioni con
     * timestamp uguali o invertiti non consentono una ripartizione temporale
     * affidabile e vengono ignorati ai fini del singolo segmento.
     */
    fn calculate_trip_distance_between(
        positions: &[Position],
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> f64 {
        if end <= start {
            return 0.0;
        }

        positions.windows(2).map(|pair| {
            let first = &pair[0];
            let second = &pair[1];
            let total_millis = (second.created_at - first.created_at).num_milliseconds();
            if total_millis <= 0 {
                return 0.0;
            }

            let overlap_start = first.created_at.max(start);
            let overlap_end = second.created_at.min(end);
            if overlap_end <= overlap_start {
                return 0.0;
            }

            let overlap_millis = (overlap_end - overlap_start).num_milliseconds();
            let first_sample = PositionSample {
                lat: first.latitude,
                long: first.longitude,
                timestamp: first.created_at.timestamp(),
            };
            let second_sample = PositionSample {
                lat: second.latitude,
                long: second.longitude,
                timestamp: second.created_at.timestamp(),
            };
            let distance = crate::domain::stats::haversine_distance_km(
                &first_sample,
                &second_sample,
            );
            distance * (overlap_millis as f64 / total_millis as f64)
        }).sum()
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
    ) -> Result<(u64, u64), sqlx::Error> {
        let mut total_movement_secs = 0_u64;

        let mut total_pause_secs = 0_u64;

        let now = Utc::now();

        for trip in trips {
            /*
             * Intersezione:
             *
             * [trip] ∩ [range]
             */
            let effective_start = if trip.start_time > range_start {
                trip.start_time
            } else {
                range_start
            };

            let trip_end = trip.end_time.unwrap_or(now);

            let effective_end = if trip_end < range_end {
                trip_end
            } else {
                range_end
            };

            if effective_end <= effective_start {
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
            let events = self.status_repository.find_by_trip(trip.id).await?;

            let (movement_secs, pause_secs) =
                Self::calculate_trip_durations(&events, effective_start, effective_end);

            total_movement_secs += movement_secs;

            total_pause_secs += pause_secs;
        }

        Ok((total_movement_secs, total_pause_secs))
    }

    /*
     * Ricostruisce le durate a partire dagli eventi di stato.
     *
     * MOVING -> STOPPED viene emesso soltanto dopo 180 secondi
     * di coordinate invariate. Quando viene riconosciuta una sosta,
     * attribuiamo retroattivamente quei 180 secondi alla pausa.
     *
     * La retrodatazione non puo' precedere l'ultimo ingresso in MOVING:
     * in particolare non attraversa un periodo DISCONNECTED.
     * Gli intervalli sono poi intersecati con [start, end], cosi' anche
     * una sosta che attraversa la mezzanotte viene ripartita correttamente.
     */
    fn calculate_trip_durations(
        events: &[StatusEvent],
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> (u64, u64) {
        if end <= start {
            return (0, 0);
        }

        // Eventi cronologici, con il solo istante di ingresso in STOPPED
        // eventualmente anticipato. Gli eventi restano nell'ordine originale.
        let mut transitions: Vec<(DateTime<Utc>, &str)> = Vec::with_capacity(events.len());
        let mut previous_status = "DISCONNECTED";
        let mut moving_since: Option<DateTime<Utc>> = None;

        for event in events {
            let next_status = event.status.as_str();
            let mut effective_time = event.created_at;

            if previous_status.eq_ignore_ascii_case("MOVING")
                && next_status.eq_ignore_ascii_case("STOPPED")
            {
                if let Some(moving_start) = moving_since {
                    // Mai prima dell'ingresso in MOVING, anche in caso di
                    // viaggio appena iniziato o riconnessione recente.
                    effective_time = (event.created_at - Duration::seconds(180))
                        .max(moving_start);
                }
            }

            if next_status.eq_ignore_ascii_case("MOVING")
                && !previous_status.eq_ignore_ascii_case("MOVING")
            {
                moving_since = Some(event.created_at);
            } else if !next_status.eq_ignore_ascii_case("MOVING") {
                moving_since = None;
            }

            transitions.push((effective_time, next_status));
            previous_status = next_status;
        }

        let mut cursor = start;
        let mut current_status = "DISCONNECTED";
        let mut movement_secs = 0_u64;
        let mut pause_secs = 0_u64;

        for (transition_time, next_status) in transitions {
            if transition_time <= start {
                current_status = next_status;
                continue;
            }
            if transition_time >= end {
                break;
            }

            let seconds = transition_time
                .signed_duration_since(cursor)
                .num_seconds()
                .max(0) as u64;
            Self::add_duration(
                current_status,
                seconds,
                &mut movement_secs,
                &mut pause_secs,
            );
            current_status = next_status;
            cursor = transition_time;
        }

        let seconds = end.signed_duration_since(cursor).num_seconds().max(0) as u64;
        Self::add_duration(
            current_status,
            seconds,
            &mut movement_secs,
            &mut pause_secs,
        );

        (movement_secs, pause_secs)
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
        match status.to_ascii_uppercase().as_str() {
            "MOVING" => {
                *movement_secs += duration_secs;
            }

            "STOPPED" => {
                *pause_secs += duration_secs;
            }

            /*
             * DISCONNECTED
             * o eventuali valori sconosciuti.
             */
            _ => {}
        }
    }
}

#[cfg(test)]
mod duration_tests {
    use super::*;

    fn at(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_700_000_000 + seconds, 0).single().unwrap()
    }

    fn event(status: &str, seconds: i64) -> StatusEvent {
        StatusEvent {
            id: Uuid::new_v4(),
            trip_id: Uuid::nil(),
            status: status.to_string(),
            created_at: at(seconds),
        }
    }

    #[test]
    fn five_minutes_immobile_are_five_minutes_of_pause() {
        let events = vec![event("MOVING", 0), event("STOPPED", 480), event("MOVING", 600)];
        // Il conducente si ferma a 300, STOPPED e' riconosciuto a 480.
        assert_eq!(StatsService::calculate_trip_durations(&events, at(0), at(600)), (300, 300));
    }

    #[test]
    fn pause_is_clipped_at_period_boundary() {
        let events = vec![event("MOVING", 0), event("STOPPED", 480), event("MOVING", 600)];
        // La pausa effettiva inizia a 300, quindi [360, 540] e' tutta pausa.
        assert_eq!(StatsService::calculate_trip_durations(&events, at(360), at(540)), (0, 180));
    }

    #[test]
    fn pause_never_extends_before_a_reconnection() {
        let events = vec![
            event("MOVING", 0),
            event("DISCONNECTED", 60),
            event("MOVING", 400),
            event("STOPPED", 500),
            event("MOVING", 550),
        ];
        // Solo 100 secondi dopo la riconnessione possono diventare pausa.
        assert_eq!(StatsService::calculate_trip_durations(&events, at(0), at(550)), (60, 150));
    }

    #[test]
    fn no_stop_event_means_no_retroactive_pause() {
        let events = vec![event("MOVING", 0), event("DISCONNECTED", 300)];
        assert_eq!(StatsService::calculate_trip_durations(&events, at(0), at(500)), (300, 0));
    }

    #[test]
    fn stopped_interval_remains_pause_after_range_starts() {
        let events = vec![event("MOVING", 0), event("STOPPED", 480)];
        assert_eq!(StatsService::calculate_trip_durations(&events, at(500), at(650)), (0, 150));
    }
}

#[cfg(test)]
mod boundary_distance_tests {
    use super::*;

    fn time(seconds: i64) -> DateTime<Utc> {
        Utc.timestamp_opt(1_700_000_000 + seconds, 0).single().unwrap()
    }

    fn sample(trip_id: Uuid, seconds: i64, lat: f64) -> Position {
        Position {
            id: Uuid::new_v4(),
            trip_id,
            latitude: lat,
            longitude: 7.0,
            created_at: time(seconds),
        }
    }

    #[test]
    fn crossing_midnight_splits_distance_between_days() {
        let trip = Uuid::new_v4();
        let points = vec![sample(trip, 0, 45.0), sample(trip, 60, 45.006)];
        let before = StatsService::calculate_trip_distance_between(&points, time(0), time(30));
        let after = StatsService::calculate_trip_distance_between(&points, time(30), time(60));
        let whole = StatsService::calculate_trip_distance_between(&points, time(0), time(60));
        assert!(whole > 0.0);
        assert!((before - after).abs() < 1e-9);
        assert!((before + after - whole).abs() < 1e-9);
    }

    #[test]
    fn distance_window_outside_trip_is_zero() {
        let trip = Uuid::new_v4();
        let points = vec![sample(trip, 0, 45.0), sample(trip, 60, 45.006)];
        assert_eq!(StatsService::calculate_trip_distance_between(&points, time(100), time(160)), 0.0);
        assert_eq!(StatsService::calculate_trip_distance_between(&points, time(-60), time(-1)), 0.0);
    }

    #[test]
    fn equal_timestamps_do_not_create_phantom_distance() {
        let trip = Uuid::new_v4();
        let points = vec![sample(trip, 0, 45.0), sample(trip, 0, 45.006)];
        assert_eq!(StatsService::calculate_trip_distance_between(&points, time(-10), time(10)), 0.0);
    }

    #[test]
    fn multiple_segments_split_additively_across_boundary() {
        let trip = Uuid::new_v4();
        let points = vec![sample(trip, 0, 45.0), sample(trip, 60, 45.006), sample(trip, 120, 45.012)];
        let before = StatsService::calculate_trip_distance_between(&points, time(0), time(75));
        let after = StatsService::calculate_trip_distance_between(&points, time(75), time(120));
        let whole = StatsService::calculate_trip_distance_between(&points, time(0), time(120));
        assert!((before + after - whole).abs() < 1e-9);
    }
}
