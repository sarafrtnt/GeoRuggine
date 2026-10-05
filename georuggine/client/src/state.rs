// gestione stato client

/* 
 * strutture dati di supporto per la gestione dello stato del Client
 */
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coordinate {
    pub lat: f64, 
    pub long: f64,
}

impl Coordinate {
    pub fn new(lat: f64, long: f64) -> Self {
        Self { lat, long }
    }
}

#[derive(Debug)]
pub struct ClientState {
    pub user_id: Option<i64>,
    pub username: Option<String>,
    pub session_token: Option<String>,
    pub current_trip_id: Option<i64>,
    pub current_position: Coordinate,
}

impl ClientState {
    pub fn new(start_pos: Coordinate) -> Self {
        Self { 
            user_id: None,                  // campo valorizzato dopo il login
            username: None,                 // campo valorizzato dopo il login  
            session_token: None,            // campo valorizzato dopo il login
            current_trip_id: None,          // campo valorizzato dopo StartTrip (dopo l'inizio o creazione di un viaggio)
            current_position: start_pos     // campo valorizzato in fase di creazione dal generatore RandomWalker
        }   
    }

    pub fn start_trip(&mut self, trip_id: i64) {
        self.current_trip_id = Some(trip_id);
    }

    pub fn end_trip(&mut self) {
        self.current_trip_id = None;
    }
}