use std::collections::HashMap;
use std::time::{Duration, Instant};

use uuid::Uuid;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStatus {
    Disconnected,
    Stopped,
    Moving,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusTransition {
    // Stato precedente dell'utente.
    pub from: UserStatus,

    // Nuovo stato dell'utente dopo l'aggiornamento.
    pub to: UserStatus,
}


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
pub struct ConnectedUser {
    pub current_status: UserStatus,

    // UUID del trip attualmente attivo.
    pub current_trip_id: Option<Uuid>,

    pub last_position: Option<Coordinate>,

    // Istante dell'ultima variazione effettiva di posizione.
    // Serve per stabilire quando un utente passa da MOVING a STOPPED.
    pub last_position_change_time: Instant,

    // Istante dell'ultimo aggiornamento ricevuto dal client.
    // Serve per stabilire quando un utente deve essere considerato DISCONNECTED.
    pub last_position_received_time: Instant,
}


impl ConnectedUser {
    pub fn new() -> Self {
        let now = Instant::now();

        Self {
            current_status: UserStatus::Disconnected,
            current_trip_id: None,
            last_position: None,
            last_position_change_time: now,
            last_position_received_time: now,
        }
    }


    pub fn update_position(
        &mut self,
        new_position: Coordinate,
    ) -> UserStatus {
        let now = Instant::now();

        // Ogni posizione ricevuta conferma che il client sta ancora comunicando.
        self.last_position_received_time = now;

        match self.last_position {
            None => {
                /*
                 * Prima posizione ricevuta:
                 * non abbiamo ancora una posizione precedente da confrontare,
                 * quindi consideriamo il veicolo in movimento.
                 */
                self.last_position = Some(new_position);
                self.last_position_change_time = now;
                self.current_status = UserStatus::Moving;
            }

            Some(previous_position) => {
                if previous_position != new_position {
                    /*
                     * La posizione è cambiata:
                     * il veicolo è in movimento.
                     */
                    self.last_position = Some(new_position);
                    self.last_position_change_time = now;
                    self.current_status = UserStatus::Moving;
                } else if now.duration_since(self.last_position_change_time)
                    >= Duration::from_secs(180)
                {
                    /*
                     * La posizione non cambia da almeno 3 minuti:
                     * il veicolo viene considerato fermo.
                     */
                    self.current_status = UserStatus::Stopped;
                }
            }
        }

        self.current_status
    }


    pub fn update_position_with_transition(
        &mut self,
        new_position: Coordinate,
    ) -> (UserStatus, Option<StatusTransition>) {
        /*
         * Salviamo lo stato prima dell'aggiornamento per poter capire
         * se la nuova posizione ha prodotto un vero cambio di stato.
         */
        let previous_status = self.current_status;

        let new_status = self.update_position(new_position);

        /*
         * Generiamo una transizione solo se lo stato è realmente cambiato.
         *
         * Esempio:
         * MOVING -> MOVING non produce alcun evento.
         * MOVING -> STOPPED produce invece una transizione.
         */
        let transition = if previous_status != new_status {
            Some(StatusTransition {
                from: previous_status,
                to: new_status,
            })
        } else {
            None
        };

        (new_status, transition)
    }


    pub fn check_disconnected(
        &mut self,
        timeout: Duration,
    ) -> UserStatus {
        let now = Instant::now();

        /*
         * Se non riceviamo aggiornamenti entro il timeout,
         * il client viene considerato disconnesso.
         */
        if now.duration_since(self.last_position_received_time) >= timeout {
            self.current_status = UserStatus::Disconnected;
        }

        self.current_status
    }


    pub fn check_disconnected_with_transition(
        &mut self,
        timeout: Duration,
    ) -> (UserStatus, Option<StatusTransition>) {
        /*
         * Salviamo lo stato precedente per verificare
         * se il controllo del timeout genera una transizione.
         */
        let previous_status = self.current_status;

        let new_status = self.check_disconnected(timeout);

        /*
         * Se l'utente era già DISCONNECTED non produciamo
         * una nuova transizione ad ogni controllo del watchdog.
         */
        let transition = if previous_status != new_status {
            Some(StatusTransition {
                from: previous_status,
                to: new_status,
            })
        } else {
            None
        };

        (new_status, transition)
    }
}


#[derive(Debug, Default)]
pub struct ServerState {
    /*
     * Lo user_id viene usato direttamente come chiave della HashMap.
     *
     * Non è quindi necessario memorizzarlo anche dentro ConnectedUser.
     *
     * Dopo la migrazione PostgreSQL lo user_id è un UUID.
     */
    pub connected_users: HashMap<Uuid, ConnectedUser>,
}


impl ServerState {
    pub fn new() -> Self {
        Self {
            connected_users: HashMap::new(),
        }
    }


    pub fn get_or_create_user(
        &mut self,
        user_id: Uuid,
    ) -> &mut ConnectedUser {
        /*
         * Se l'utente è già presente restituiamo il suo stato runtime.
         * Altrimenti creiamo una nuova entry inizialmente DISCONNECTED.
         */
        self.connected_users
            .entry(user_id)
            .or_insert_with(ConnectedUser::new)
    }


    pub fn check_disconnected_users_with_transitions(
        &mut self,
        timeout: Duration,
    ) -> Vec<(Uuid, StatusTransition)> {
        /*
         * Raccogliamo solo i cambi di stato realmente avvenuti.
         *
         * Ogni elemento contiene:
         * - UUID dell'utente;
         * - transizione rilevata.
         *
         * Questa informazione verrà successivamente utilizzata
         * per salvare gli eventi nella tabella status_event.
         */
        let mut transitions = Vec::new();

        for (user_id, user) in self.connected_users.iter_mut() {
            let (_, transition) =
                user.check_disconnected_with_transition(timeout);

            if let Some(transition) = transition {
                transitions.push((*user_id, transition));
            }
        }

        transitions
    }
}


#[cfg(test)]
mod tests {
    use super::*;


    /*
     * Genera UUID deterministici per i test.
     *
     * Evitiamo Uuid::new_v4() per rendere i test
     * completamente riproducibili.
     */
    fn test_uuid(value: u128) -> Uuid {
        Uuid::from_u128(value)
    }


    #[test]
    fn new_user_starts_disconnected() {
        let user = ConnectedUser::new();

        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );
    }


    #[test]
    fn first_position_sets_moving() {
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        let status = user.update_position(pos);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(pos)
        );
    }


    #[test]
    fn changed_position_keeps_user_moving() {
        let mut user = ConnectedUser::new();

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        user.update_position(pos1);

        let status = user.update_position(pos2);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(pos2)
        );
    }


    #[test]
    fn unchanged_position_before_three_minutes_keeps_user_moving() {
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        let status = user.update_position(pos);

        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn unchanged_position_for_three_minutes_sets_stopped() {
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        // Simuliamo più di 3 minuti senza movimento.
        user.last_position_change_time =
            Instant::now() - Duration::from_secs(181);

        let status = user.update_position(pos);

        assert_eq!(
            status,
            UserStatus::Stopped
        );
    }


    #[test]
    fn stopped_user_becomes_moving_when_position_changes() {
        let mut user = ConnectedUser::new();

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        user.update_position(pos1);

        // Simuliamo una sosta superiore ai 3 minuti.
        user.last_position_change_time =
            Instant::now() - Duration::from_secs(181);

        user.update_position(pos1);

        assert_eq!(
            user.current_status,
            UserStatus::Stopped
        );

        let status = user.update_position(pos2);

        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn user_becomes_disconnected_after_timeout() {
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        // Simuliamo più di 40 secondi senza aggiornamenti.
        user.last_position_received_time =
            Instant::now() - Duration::from_secs(41);

        let status = user.check_disconnected(
            Duration::from_secs(40)
        );

        assert_eq!(
            status,
            UserStatus::Disconnected
        );
    }


    #[test]
    fn user_does_not_disconnect_before_timeout() {
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        // Dopo soli 20 secondi il client deve essere ancora attivo.
        user.last_position_received_time =
            Instant::now() - Duration::from_secs(20);

        let status = user.check_disconnected(
            Duration::from_secs(40)
        );

        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn server_state_creates_user_on_first_position() {
        let mut state = ServerState::new();

        let user_id = test_uuid(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        let user = state.get_or_create_user(user_id);

        let status = user.update_position(pos);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert!(
            state.connected_users.contains_key(&user_id)
        );
    }


    #[test]
    fn server_state_updates_existing_user() {
        let mut state = ServerState::new();

        let user_id = test_uuid(1);

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        {
            let user = state.get_or_create_user(user_id);
            user.update_position(pos1);
        }

        {
            let user = state.get_or_create_user(user_id);

            let status = user.update_position(pos2);

            assert_eq!(
                status,
                UserStatus::Moving
            );
        }

        let user = state
            .connected_users
            .get(&user_id)
            .unwrap();

        assert_eq!(
            user.current_status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(pos2)
        );
    }


    #[test]
    fn server_state_marks_inactive_users_as_disconnected() {
        let mut state = ServerState::new();

        let user_id = test_uuid(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        {
            let user = state.get_or_create_user(user_id);

            user.update_position(pos);

            // Simuliamo un client che non invia più aggiornamenti.
            user.last_position_received_time =
                Instant::now() - Duration::from_secs(41);
        }

        let transitions =
            state.check_disconnected_users_with_transitions(
                Duration::from_secs(40)
            );

        assert_eq!(
            transitions.len(),
            1
        );

        assert_eq!(
            state.connected_users
                .get(&user_id)
                .unwrap()
                .current_status,
            UserStatus::Disconnected
        );
    }


    #[test]
    fn first_position_generates_disconnected_to_moving_transition() {
        /*
         * Un nuovo utente parte da DISCONNECTED.
         * La prima posizione deve quindi generare:
         * DISCONNECTED -> MOVING.
         */
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        let (status, transition) =
            user.update_position_with_transition(pos);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            transition,
            Some(StatusTransition {
                from: UserStatus::Disconnected,
                to: UserStatus::Moving,
            })
        );
    }


    #[test]
    fn moving_to_moving_does_not_generate_transition() {
        /*
         * L'utente è già MOVING.
         * Una nuova posizione diversa mantiene lo stesso stato,
         * quindi non deve essere prodotto alcun evento.
         */
        let mut user = ConnectedUser::new();

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        user.update_position(pos1);

        let (status, transition) =
            user.update_position_with_transition(pos2);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            transition,
            None
        );
    }


    #[test]
    fn moving_to_stopped_generates_transition() {
        /*
         * Simuliamo almeno 3 minuti senza variazione di posizione.
         * Deve essere rilevata MOVING -> STOPPED.
         */
        let mut user = ConnectedUser::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        user.last_position_change_time =
            Instant::now() - Duration::from_secs(181);

        let (status, transition) =
            user.update_position_with_transition(pos);

        assert_eq!(
            status,
            UserStatus::Stopped
        );

        assert_eq!(
            transition,
            Some(StatusTransition {
                from: UserStatus::Moving,
                to: UserStatus::Stopped,
            })
        );
    }


    #[test]
    fn stopped_to_moving_generates_transition() {
        /*
         * Dopo una sosta, una nuova posizione diversa
         * deve produrre STOPPED -> MOVING.
         */
        let mut user = ConnectedUser::new();

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        user.update_position(pos1);

        user.last_position_change_time =
            Instant::now() - Duration::from_secs(181);

        user.update_position(pos1);

        let (status, transition) =
            user.update_position_with_transition(pos2);

        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            transition,
            Some(StatusTransition {
                from: UserStatus::Stopped,
                to: UserStatus::Moving,
            })
        );
    }


    #[test]
    fn timeout_generates_moving_to_disconnected_transition() {
        /*
         * Simuliamo un utente MOVING che non invia più posizioni
         * oltre il timeout previsto.
         *
         * Il watchdog deve rilevare:
         * MOVING -> DISCONNECTED.
         */
        let mut state = ServerState::new();

        let user_id = test_uuid(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        {
            let user = state.get_or_create_user(user_id);

            user.update_position(pos);

            user.last_position_received_time =
                Instant::now() - Duration::from_secs(41);
        }

        let transitions =
            state.check_disconnected_users_with_transitions(
                Duration::from_secs(40)
            );

        assert_eq!(
            transitions.len(),
            1
        );

        assert_eq!(
            transitions[0],
            (
                user_id,
                StatusTransition {
                    from: UserStatus::Moving,
                    to: UserStatus::Disconnected,
                }
            )
        );
    }
}