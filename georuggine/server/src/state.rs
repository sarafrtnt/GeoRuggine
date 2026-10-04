use std::collections::HashMap;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStatus {
    Disconnected,
    Stopped,
    Moving,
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
    pub user_id: i64,
    pub current_status: UserStatus,
    pub current_trip_id: Option<i64>,
    pub last_position: Option<Coordinate>,
    pub last_position_change_time: Instant,
    pub last_position_received_time: Instant,
}

impl ConnectedUser {
    pub fn new(user_id: i64) -> Self {
        let now = Instant::now();

        Self {
            user_id,
            current_status: UserStatus::Disconnected,
            current_trip_id: None,
            last_position: None,
            last_position_change_time: now,
            last_position_received_time: now,
        }
    }

    pub fn update_position(&mut self, new_position: Coordinate) -> UserStatus {
        let now = Instant::now();

        // Ogni volta che riceviamo una posizione,
        // aggiorniamo il momento dell'ultimo messaggio ricevuto.
        self.last_position_received_time = now;

        match self.last_position {
            None => {
                // Prima posizione ricevuta:
                // consideriamo il veicolo in movimento.
                self.last_position = Some(new_position);
                self.last_position_change_time = now;
                self.current_status = UserStatus::Moving;
            }

            Some(previous_position) => {
                if previous_position != new_position {
                    // La posizione è cambiata:
                    // il veicolo è in movimento.
                    self.last_position = Some(new_position);
                    self.last_position_change_time = now;
                    self.current_status = UserStatus::Moving;
                } else if now.duration_since(self.last_position_change_time)
                    >= Duration::from_secs(180)
                {
                    // La posizione non cambia da almeno 3 minuti:
                    // il veicolo viene considerato fermo.
                    self.current_status = UserStatus::Stopped;
                }
            }
        }

        self.current_status
    }

    pub fn check_disconnected(&mut self, timeout: Duration) -> UserStatus {
        let now = Instant::now();

        if now.duration_since(self.last_position_received_time) >= timeout {
            self.current_status = UserStatus::Disconnected;
        }

        self.current_status
    }
}

#[derive(Debug, Default)]
pub struct ServerState {
    pub connected_users: HashMap<i64, ConnectedUser>,
}

impl ServerState {
    pub fn new() -> Self {
        Self {
            connected_users: HashMap::new(),
        }
    }

    pub fn get_or_create_user(&mut self, user_id: i64) -> &mut ConnectedUser {
        self.connected_users
            .entry(user_id)
            .or_insert_with(|| ConnectedUser::new(user_id))
    }

    pub fn update_user_position(
        &mut self,
        user_id: i64,
        new_position: Coordinate,
    ) -> UserStatus {
        let user = self.get_or_create_user(user_id);

        user.update_position(new_position)
    }

    pub fn get_user_status(
        &self,
        user_id: i64,
    ) -> Option<UserStatus> {
        self.connected_users
            .get(&user_id)
            .map(|user| user.current_status)
    }

    pub fn check_disconnected_users(&mut self, timeout: Duration) {
        for user in self.connected_users.values_mut() {
            user.check_disconnected(timeout);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_user_starts_disconnected() {
        let user = ConnectedUser::new(1);

        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );
    }

    #[test]
    fn first_position_sets_moving() {
        let mut user = ConnectedUser::new(1);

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
        let mut user = ConnectedUser::new(1);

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
        let mut user = ConnectedUser::new(1);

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
        let mut user = ConnectedUser::new(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

        // Simuliamo il passaggio di oltre 3 minuti
        // senza aspettare realmente 180 secondi.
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
        let mut user = ConnectedUser::new(1);

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        user.update_position(pos1);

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

        assert_eq!(
            user.last_position,
            Some(pos2)
        );
    }

    #[test]
    fn user_becomes_disconnected_after_timeout() {
        let mut user = ConnectedUser::new(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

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
        let mut user = ConnectedUser::new(1);

        let pos = Coordinate::new(45.0703, 7.6869);

        user.update_position(pos);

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

        let pos = Coordinate::new(45.0703, 7.6869);

        let status = state.update_user_position(1, pos);

        assert_eq!(status, UserStatus::Moving);

        assert!(state.connected_users.contains_key(&1));
    }

    #[test]
    fn server_state_updates_existing_user() {
        let mut state = ServerState::new();

        let pos1 = Coordinate::new(45.0703, 7.6869);
        let pos2 = Coordinate::new(45.0704, 7.6870);

        state.update_user_position(1, pos1);

        let status = state.update_user_position(1, pos2);

        assert_eq!(status, UserStatus::Moving);

        assert_eq!(
            state.get_user_status(1),
            Some(UserStatus::Moving)
        );

        assert_eq!(
            state.connected_users
                .get(&1)
                .unwrap()
                .last_position,
            Some(pos2)
        );
    }

    #[test]
    fn server_state_marks_inactive_users_as_disconnected() {
        let mut state = ServerState::new();

        let pos = Coordinate::new(45.0703, 7.6869);

        state.update_user_position(1, pos);

        let user = state.connected_users
            .get_mut(&1)
            .unwrap();

        user.last_position_received_time =
            Instant::now() - Duration::from_secs(41);

        state.check_disconnected_users(
            Duration::from_secs(40)
        );

        assert_eq!(
            state.get_user_status(1),
            Some(UserStatus::Disconnected)
        );
    }
}