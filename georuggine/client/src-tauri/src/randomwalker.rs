// generatore pseudocasuale di coordinate

use crate::state::Coordinate;
use rand::{rngs::StdRng, RngExt, SeedableRng};


// configurazione iniziale del generatore
pub struct RandomWalkerConfig {
    seed: u64,

    start_position: Coordinate,

    // dimensione massima della variazione della posizione
    // ad ogni aggiornamento, per impedire salti geografici eccessivi
    max_step_size: f64,

    // probabilità di fermarsi ad ogni aggiornamento,
    // per simulare pause o soste del viaggiatore
    stop_probability: f64,

    min_stop_ticks: u32,

    max_stop_ticks: u32,
}


impl RandomWalkerConfig {
    pub fn new(
        seed: u64,
        start_position: Coordinate,
        max_step_size: f64,
        stop_probability: f64,
        min_stop_ticks: u32,
        max_stop_ticks: u32,
    ) -> Self {

        // validazione dei parametri in input
        assert!(max_step_size >= 0.0);

        assert!(
            (0.0..=1.0).contains(&stop_probability)
        );

        assert!(min_stop_ticks >= 1);

        assert!(
            max_stop_ticks >= min_stop_ticks
        );


        Self {
            seed,
            start_position,
            max_step_size,
            stop_probability,
            min_stop_ticks,
            max_stop_ticks,
        }
    }
}


// stato dinamico del generatore / simulatore
pub struct RandomWalker {
    // rng = random number generator
    rng: StdRng,

    current_position: Coordinate,

    max_step_size: f64,

    stop_probability: f64,

    // numero di tick di stop rimanenti
    // per la sosta corrente
    remaining_stop_ticks: u32,

    min_stop_ticks: u32,

    max_stop_ticks: u32,
}


impl RandomWalker {

    pub fn new(
        config: RandomWalkerConfig,
    ) -> Self {

        let rng =
            StdRng::seed_from_u64(
                config.seed
            );


        Self {
            rng,

            current_position:
                config.start_position,

            max_step_size:
                config.max_step_size,

            stop_probability:
                config.stop_probability,

            remaining_stop_ticks: 0,

            min_stop_ticks:
                config.min_stop_ticks,

            max_stop_ticks:
                config.max_stop_ticks,
        }
    }


    pub fn next_position(
        &mut self,
    ) -> Coordinate {

        /*
         * Se il walker è già fermo,
         * rimane nella stessa posizione
         * fino alla fine della pausa.
         */
        if self.remaining_stop_ticks > 0 {

            self.remaining_stop_ticks -= 1;

            return self.current_position;
        }


        /*
         * Se non siamo già in pausa,
         * decidiamo casualmente se iniziarne una.
         */
        let should_stop =
            self.rng
                .random_bool(
                    self.stop_probability
                );


        if should_stop {

            let stop_ticks =
                self.rng.random_range(
                    self.min_stop_ticks
                        ..=
                    self.max_stop_ticks
                );


            /*
             * Il tick corrente conta già
             * come primo tick di pausa.
             */
            self.remaining_stop_ticks =
                stop_ticks - 1;


            return self.current_position;
        }


        /*
         * Il walker si muove.
         *
         * Generiamo una variazione casuale
         * sia per latitudine sia per longitudine.
         */
        let delta_latitude: f64 =
            self.rng.random_range(
                -self.max_step_size
                    ..=
                self.max_step_size
            );


        let delta_longitude: f64 =
            self.rng.random_range(
                -self.max_step_size
                    ..=
                self.max_step_size
            );


        self.current_position.latitude +=
            delta_latitude;


        self.current_position.longitude +=
            delta_longitude;


        self.current_position
    }


    pub fn current_position(
        &self,
    ) -> Coordinate {

        self.current_position
    }
}



// TEST
#[cfg(test)]
mod tests {

    use super::*;
    use crate::state::Coordinate;


    /*
     * Verifica che, quando viene creato
     * il RandomWalker, la posizione iniziale
     * sia quella passata nella configurazione.
     */
    #[test]
    fn initial_position_is_correct() {

        let start =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        let config =
            RandomWalkerConfig::new(
                42,
                start,
                0.001,
                0.2,
                2,
                8,
            );


        let walker =
            RandomWalker::new(
                config
            );


        assert_eq!(
            walker.current_position(),
            start
        );
    }


    /*
     * Test di determinismo.
     *
     * Due RandomWalker con la stessa
     * configurazione e lo stesso seed
     * devono produrre la stessa sequenza.
     */
    #[test]
    fn same_seed_same_sequence() {

        let start =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        let config1 =
            RandomWalkerConfig::new(
                42,
                start,
                0.001,
                0.2,
                2,
                8,
            );


        let config2 =
            RandomWalkerConfig::new(
                42,
                start,
                0.001,
                0.2,
                2,
                8,
            );


        let mut walker1 =
            RandomWalker::new(
                config1
            );


        let mut walker2 =
            RandomWalker::new(
                config2
            );


        for _ in 0..20 {

            assert_eq!(
                walker1.next_position(),
                walker2.next_position()
            );
        }
    }


    /*
     * Verifica che ogni spostamento
     * rispetti il max_step_size.
     */
    #[test]
    fn movement_respects_max_step_size() {

        let start =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        let max_step_size = 0.001;


        /*
         * stop_probability = 0.0:
         * il walker non entra mai
         * in pausa in questo test.
         */
        let config =
            RandomWalkerConfig::new(
                42,
                start,
                max_step_size,
                0.0,
                2,
                8,
            );


        let mut walker =
            RandomWalker::new(
                config
            );


        for _ in 0..100 {

            let before =
                walker.current_position();


            let after =
                walker.next_position();


            let delta_latitude =
                (
                    after.latitude
                        -
                    before.latitude
                )
                .abs();


            let delta_longitude =
                (
                    after.longitude
                        -
                    before.longitude
                )
                .abs();


            assert!(
                delta_latitude
                    <=
                max_step_size
            );


            assert!(
                delta_longitude
                    <=
                max_step_size
            );
        }
    }


    /*
     * Verifica che il client possa
     * fermarsi e mantenere invariata
     * la posizione per più tick.
     */
    #[test]
    fn walker_can_stay_still() {

        let start =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        /*
         * stop_probability = 1.0:
         * appena può, il walker entra
         * sicuramente in pausa.
         *
         * La pausa dura esattamente
         * 3 tick.
         */
        let config =
            RandomWalkerConfig::new(
                42,
                start,
                0.001,
                1.0,
                3,
                3,
            );


        let mut walker =
            RandomWalker::new(
                config
            );


        let p1 =
            walker.next_position();


        let p2 =
            walker.next_position();


        let p3 =
            walker.next_position();


        assert_eq!(
            p1,
            start
        );


        assert_eq!(
            p2,
            start
        );


        assert_eq!(
            p3,
            start
        );
    }
}