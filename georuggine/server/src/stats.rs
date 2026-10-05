#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimeRange {
    Day,
    Week,
    Month,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MovementStats {
    pub total_distance_km: f64,
    pub average_speed_kmh: f64,
    pub movement_duration_secs: u64,
    pub pause_duration_secs: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionSample {
    pub lat: f64,
    pub long: f64,
    pub timestamp: i64,
}

impl MovementStats {
    pub fn empty() -> Self {
        Self {
            total_distance_km: 0.0,
            average_speed_kmh: 0.0,
            movement_duration_secs: 0,
            pause_duration_secs: 0,
        }
    }
}

/*
 * Calcola la distanza in chilometri tra due coordinate geografiche
 * utilizzando la formula di Haversine.
 *
 * La formula tiene conto della curvatura terrestre e usa:
 * - latitudine;
 * - longitudine;
 * - raggio medio terrestre.
 */
pub fn haversine_distance_km(
    first: &PositionSample,
    second: &PositionSample,
) -> f64 {
    let earth_radius_km = 6371.0_f64;

    let lat1 = first.lat.to_radians();
    let lat2 = second.lat.to_radians();

    let delta_lat =
        (second.lat - first.lat).to_radians();

    let delta_long =
        (second.long - first.long).to_radians();

    let a =
        (delta_lat / 2.0).sin().powi(2)
        + lat1.cos()
            * lat2.cos()
            * (delta_long / 2.0).sin().powi(2);

    let c =
        2.0 * a.sqrt().atan2(
            (1.0 - a).sqrt()
        );

    earth_radius_km * c
}

/*
 * Calcola la distanza totale percorsa lungo una sequenza
 * ordinata di posizioni.
 *
 * La distanza totale è ottenuta sommando la distanza
 * tra ogni coppia di posizioni consecutive.
 */
pub fn total_distance_km(
    positions: &[PositionSample],
) -> f64 {
    positions
        .windows(2)
        .map(|pair| {
            haversine_distance_km(
                &pair[0],
                &pair[1],
            )
        })
        .sum()
}

/*
 * Calcola la velocità media considerando solamente
 * il tempo effettivamente trascorso in movimento.
 *
 * Le pause non vengono incluse nel denominatore.
 *
 * La durata del movimento viene ricevuta in secondi
 * e convertita in ore prima del calcolo:
 *
 * velocità media = distanza totale / ore di movimento
 */
pub fn average_speed_kmh(
    total_distance_km: f64,
    movement_duration_secs: u64,
) -> f64 {
    /*
     * Evitiamo una divisione per zero nel caso in cui
     * non sia stato registrato alcun tempo in movimento.
     */
    if movement_duration_secs == 0 {
        return 0.0;
    }

    let movement_duration_hours =
        movement_duration_secs as f64 / 3600.0;

    total_distance_km / movement_duration_hours
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_stats_are_zeroed() {
        let stats = MovementStats::empty();

        assert_eq!(
            stats.total_distance_km,
            0.0
        );

        assert_eq!(
            stats.average_speed_kmh,
            0.0
        );

        assert_eq!(
            stats.movement_duration_secs,
            0
        );

        assert_eq!(
            stats.pause_duration_secs,
            0
        );
    }

    #[test]
    fn time_range_variants_are_distinct() {
        assert_ne!(
            TimeRange::Day,
            TimeRange::Week
        );

        assert_ne!(
            TimeRange::Week,
            TimeRange::Month
        );

        assert_ne!(
            TimeRange::Day,
            TimeRange::Month
        );
    }

    #[test]
    fn position_sample_stores_values() {
        let sample = PositionSample {
            lat: 45.0703,
            long: 7.6869,
            timestamp: 1_700_000_000,
        };

        assert_eq!(
            sample.lat,
            45.0703
        );

        assert_eq!(
            sample.long,
            7.6869
        );

        assert_eq!(
            sample.timestamp,
            1_700_000_000
        );
    }

    #[test]
    fn distance_between_same_position_is_zero() {
        let p1 = PositionSample {
            lat: 45.0703,
            long: 7.6869,
            timestamp: 1_700_000_000,
        };

        let p2 = PositionSample {
            lat: 45.0703,
            long: 7.6869,
            timestamp: 1_700_000_030,
        };

        let distance =
            haversine_distance_km(
                &p1,
                &p2,
            );

        assert!(
            distance.abs() < 0.000001
        );
    }

    #[test]
    fn distance_between_two_close_positions_is_positive() {
        let p1 = PositionSample {
            lat: 45.0703,
            long: 7.6869,
            timestamp: 1_700_000_000,
        };

        let p2 = PositionSample {
            lat: 45.0713,
            long: 7.6869,
            timestamp: 1_700_000_030,
        };

        let distance =
            haversine_distance_km(
                &p1,
                &p2,
            );

        assert!(
            distance > 0.0
        );
    }

    #[test]
    fn total_distance_is_zero_with_no_positions() {
        let positions: Vec<PositionSample> = Vec::new();

        let distance = total_distance_km(&positions);

        assert_eq!(
            distance,
            0.0
        );
    }

    #[test]
    fn total_distance_is_zero_with_one_position() {
        let positions = vec![
            PositionSample {
                lat: 45.0703,
                long: 7.6869,
                timestamp: 1_700_000_000,
            },
        ];

        let distance = total_distance_km(&positions);

        assert_eq!(
            distance,
            0.0
        );
    }

    #[test]
    fn total_distance_sums_consecutive_segments() {
        let positions = vec![
            PositionSample {
                lat: 45.0703,
                long: 7.6869,
                timestamp: 1_700_000_000,
            },
            PositionSample {
                lat: 45.0713,
                long: 7.6869,
                timestamp: 1_700_000_030,
            },
            PositionSample {
                lat: 45.0723,
                long: 7.6869,
                timestamp: 1_700_000_060,
            },
        ];

        let expected =
            haversine_distance_km(
                &positions[0],
                &positions[1],
            )
            + haversine_distance_km(
                &positions[1],
                &positions[2],
            );

        let distance = total_distance_km(&positions);

        assert!(
            (distance - expected).abs() < 0.000001
        );
    }

    #[test]
    fn average_speed_is_zero_when_movement_duration_is_zero() {
        let speed =
            average_speed_kmh(
                10.0,
                0,
            );

        assert_eq!(
            speed,
            0.0
        );
    }

    #[test]
    fn average_speed_is_calculated_using_movement_time() {
        /*
         * 60 km percorsi in 2 ore di movimento
         * devono produrre una velocità media di 30 km/h.
         */
        let speed =
            average_speed_kmh(
                60.0,
                7200,
            );

        assert!(
            (speed - 30.0).abs() < 0.000001
        );
    }
}