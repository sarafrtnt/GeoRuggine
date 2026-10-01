// generatore pseudocasuale di coordinate
use crate::state::Coordinate;
use rand::{rngs::StdRng, RngExt, SeedableRng};

// configurazione iniziale del generatore
pub struct RandomWalkerConfig {
    seed: u64,
    start_position: Coordinate,
    max_step_size: f64,             // dimensione massima della variazione della posizione ad ogni aggiornamento, per impedire salti geografici eccessivi
    stop_probability: f64,          // probabilità di fermarsi ad ogni aggiornamento, per simulare pause o soste del viaggiatore
    min_stop_ticks: u32,
    max_stop_ticks: u32,
}

impl RandomWalkerConfig {
    pub fn new(seed: u64, start_position: Coordinate, max_step_size: f64, stop_probability: f64, min_stop_ticks: u32, max_stop_ticks: u32) -> Self {
        
        // validazione dei parametri in input
        assert!(max_step_size >= 0.0);
        assert!((0.0..=1.0).contains(&stop_probability));
        assert!(min_stop_ticks >= 1);
        assert!(max_stop_ticks >= min_stop_ticks);

        Self {seed, start_position, max_step_size, stop_probability, min_stop_ticks, max_stop_ticks }
    }
}


// stato dinamico del generatore / simulatore
pub struct RandomWalker {
    rng: StdRng,                    // rng = random number generator
    current_position: Coordinate,
    max_step_size: f64,
    stop_probability: f64,          
    remaining_stop_ticks: u32,      // numero di tick possibili di stop rimanenti per la sosta corrente
    min_stop_ticks: u32,
    max_stop_ticks: u32,
}

impl RandomWalker {
    pub fn new(config: RandomWalkerConfig) -> Self {
        
        let rng = StdRng::seed_from_u64(config.seed);
        Self {
            rng, 
            current_position: config.start_position,
            max_step_size: config.max_step_size,
            stop_probability: config.stop_probability,
            remaining_stop_ticks: 0,
            min_stop_ticks: config.min_stop_ticks,
            max_stop_ticks: config.max_stop_ticks,
        } 
    }

    pub fn next_position(&mut self) -> Coordinate {

        // Se fermo (in pausa) e remaining_stop_ticks>0, rimane fermo
        if self.remaining_stop_ticks > 0 {
            self.remaining_stop_ticks-=1;
            return self.current_position;
        }

        // Se in movimento, decido casualmente se fermarmi o meno basandomi sulla probabilità di stop scelta
        let stop_bool = self.rng.random_bool(self.stop_probability);

        // se true, generaziona casuale dei tick di stop e rimane fermo
        if stop_bool {
            let stop_ticks = self.rng.random_range(self.min_stop_ticks..=self.max_stop_ticks);
            self.remaining_stop_ticks = stop_ticks-1;    // -1 perché il tick corrente è già in pausa
            return self.current_position;
        }

        // se false, nuova posizione e il client si muove
        let delta_lat: f64 = self.rng.random_range(-self.max_step_size..=self.max_step_size);
        let delta_long: f64 = self.rng.random_range(-self.max_step_size..=self.max_step_size);

        self.current_position.lat += delta_lat;
        self.current_position.long += delta_long;

        self.current_position
    }

    pub fn current_position(&self) -> Coordinate {
        self.current_position
    }
}



// TEST
#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Coordinate;

    // Verifica che, quando si crea il RandomWalker, la sua posizione iniziale sia davvero quella passata nella configurazione
    #[test]
    fn initial_position_is_correct() {
        let start = Coordinate::new(45.0703, 7.6869);

        let config = RandomWalkerConfig::new(
            42,
            start,
            0.001,
            0.2,
            2,
            8,
        );

        let walker = RandomWalker::new(config);

        assert_eq!(walker.current_position(), start);
    }

    // Test di riproducibilità/determinismo: due RandomWalker con la stessa config devono generare la stessa sequenza di posizioni
    #[test]
    fn same_seed_same_sequence() {
        let start = Coordinate::new(45.0703, 7.6869);

        let config1 = RandomWalkerConfig::new(
            42,
            start,
            0.001,
            0.2,
            2,
            8,
        );

        let config2 = RandomWalkerConfig::new(
            42,
            start,
            0.001,
            0.2,
            2,
            8,
        );

        let mut walker1 = RandomWalker::new(config1);
        let mut walker2 = RandomWalker::new(config2);

        for _ in 0..20 {
            assert_eq!(
                walker1.next_position(),
                walker2.next_position()
            );
        }
    }


    // Test verifica dei vincoli di movimento
    #[test]
    fn movement_respects_max_step_size() {
        let start = Coordinate::new(45.0703, 7.6869);

        let max_step_size = 0.001;

        // stop_probability = 0.0:
        // il walker non entra mai in pausa in questo test
        let config = RandomWalkerConfig::new(
            42,
            start,
            max_step_size,
            0.0,
            2,
            8,
        );

        let mut walker = RandomWalker::new(config);

        for _ in 0..100 {
            let before = walker.current_position();
            let after = walker.next_position();

            let delta_lat = (after.lat - before.lat).abs();
            let delta_long = (after.long - before.long).abs();

            assert!(delta_lat <= max_step_size);
            assert!(delta_long <= max_step_size);
        }
    }

    // Test di stop: verifica che il client possa fermarsi e rimanere fermo (probabilità di stop impostata a 1 come caso limite)
    #[test]
    fn walker_can_stay_still() {
        let start = Coordinate::new(45.0703, 7.6869);

        // stop_probability = 1.0:
        // appena può, il walker entra sicuramente in pausa.
        // La pausa dura esattamente 3 tick.
        let config = RandomWalkerConfig::new(
            42,
            start,
            0.001,
            1.0,
            3,
            3,
        );

        let mut walker = RandomWalker::new(config);

        let p1 = walker.next_position();
        let p2 = walker.next_position();
        let p3 = walker.next_position();

        assert_eq!(p1, start);
        assert_eq!(p2, start);
        assert_eq!(p3, start);
    }
}
