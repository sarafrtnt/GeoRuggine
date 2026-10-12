use std::collections::HashMap;
use std::time::{
    Duration,
    Instant,
};

use uuid::Uuid;


/*
 * Stato runtime di un utente.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UserStatus {
    Disconnected,
    Stopped,
    Moving,
}


impl UserStatus {

    /*
     * Rappresentazione utilizzata
     * nella tabella status_event.
     *
     * Deve rimanere coerente con il CHECK
     * definito nella migration PostgreSQL.
     */
    pub fn as_db_str(&self) -> &'static str {
        match self {
            UserStatus::Disconnected => {
                "DISCONNECTED"
            }

            UserStatus::Stopped => {
                "STOPPED"
            }

            UserStatus::Moving => {
                "MOVING"
            }
        }
    }
}


/*
 * Rappresenta una vera transizione
 * da uno stato a un altro.
 */
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusTransition {
    pub from: UserStatus,

    pub to: UserStatus,
}


/*
 * Coordinata ricevuta dal client.
 */
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coordinate {
    pub lat: f64,

    pub long: f64,
}


impl Coordinate {
    pub fn new(
        lat: f64,
        long: f64,
    ) -> Self {
        Self {
            lat,
            long,
        }
    }
}


/*
 * Stato runtime associato a un utente.
 *
 * Questo stato non sostituisce PostgreSQL:
 * contiene solamente le informazioni temporanee
 * necessarie alla macchina a stati.
 */
#[derive(Debug, Clone)]
pub struct ConnectedUser {
    pub current_status: UserStatus,

    /*
     * UUID del trip attualmente attivo.
     */
    pub current_trip_id: Option<Uuid>,

    /*
     * Istanza client che possiede attualmente
     * il diritto di produrre coordinate
     * per il trip attivo.
     *
     * None significa che nessuna istanza
     * possiede il tracking e una nuova istanza
     * può acquisirlo.
     */
    pub tracking_owner_instance_id: Option<Uuid>,

    /*
     * Ultima posizione ricevuta.
     */
    pub last_position: Option<Coordinate>,

    /*
     * Istante dell'ultima variazione effettiva
     * della posizione.
     *
     * Serve per determinare il passaggio
     * MOVING -> STOPPED dopo 3 minuti.
     */
    pub last_position_change_time: Instant,

    /*
     * Istante dell'ultimo aggiornamento
     * ricevuto dal client.
     *
     * Serve al watchdog per rilevare
     * la disconnessione.
     */
    pub last_position_received_time: Instant,
}


impl ConnectedUser {

    /*
     * Un nuovo utente runtime nasce
     * nello stato DISCONNECTED.
     */
    pub fn new() -> Self {
        let now =
            Instant::now();


        Self {
            current_status:
                UserStatus::Disconnected,

            current_trip_id:
                None,
            
            tracking_owner_instance_id:
                None,

            last_position:
                None,

            last_position_change_time:
                now,

            last_position_received_time:
                now,
        }
    }


    /*
     * Prepara completamente lo stato runtime
     * per l'inizio di un nuovo trip.
     *
     * Non dobbiamo mantenere posizione,
     * stato o timer appartenenti
     * al viaggio precedente.
     */
    pub fn reset_for_new_trip(
        &mut self,
        trip_id: Uuid,
    ) {
        let now =
            Instant::now();


        self.current_status =
            UserStatus::Disconnected;

        self.current_trip_id =
            Some(trip_id);

        self.tracking_owner_instance_id =
            None;

        self.last_position =
            None;

        self.last_position_change_time =
            now;

        self.last_position_received_time =
            now;
    }


    /*
     * Pulisce completamente lo stato runtime
     * quando il trip termina.
     */
    pub fn reset_after_trip(
        &mut self,
    ) {
        let now =
            Instant::now();


        self.current_status =
            UserStatus::Disconnected;

        self.current_trip_id =
            None;
        
        self.tracking_owner_instance_id =
            None;

        self.last_position =
            None;

        self.last_position_change_time =
            now;

        self.last_position_received_time =
            now;
    }


    /*
     * Aggiorna lo stato in seguito
     * alla ricezione di una posizione.
     */
    pub fn update_position(
        &mut self,
        new_position: Coordinate,
    ) -> UserStatus {
        let now =
            Instant::now();


        /*
         * Qualunque posizione ricevuta
         * dimostra che il client sta comunicando.
         */
        self.last_position_received_time =
            now;


        /*
         * Se l'utente era DISCONNECTED,
         * una nuova posizione rappresenta
         * la ripresa della comunicazione.
         *
         * Lo consideriamo MOVING anche se
         * la coordinata coincide con l'ultima
         * conosciuta prima della disconnessione.
         *
         * Durante la disconnessione non possiamo
         * sapere con certezza cosa sia successo,
         * quindi ripartiamo da un nuovo riferimento.
         */
        if self.current_status
            == UserStatus::Disconnected
        {
            self.last_position =
                Some(new_position);

            self.last_position_change_time =
                now;

            self.current_status =
                UserStatus::Moving;


            return self.current_status;
        }


        match self.last_position {

            /*
             * Prima posizione del trip.
             */
            None => {
                self.last_position =
                    Some(new_position);

                self.last_position_change_time =
                    now;

                self.current_status =
                    UserStatus::Moving;
            }


            Some(previous_position) => {

                /*
                 * La posizione è cambiata:
                 * il veicolo è in movimento.
                 */
                if previous_position
                    != new_position
                {
                    self.last_position =
                        Some(new_position);

                    self.last_position_change_time =
                        now;

                    self.current_status =
                        UserStatus::Moving;
                }

                /*
                 * La posizione è invariata
                 * da almeno 3 minuti:
                 * il veicolo è fermo.
                 */
                else if now
                    .duration_since(
                        self.last_position_change_time
                    )
                    >= Duration::from_secs(180)
                {
                    self.current_status =
                        UserStatus::Stopped;
                }
            }
        }


        self.current_status
    }


    /*
     * Aggiorna la posizione e restituisce
     * anche l'eventuale transizione prodotta.
     */
    pub fn update_position_with_transition(
        &mut self,
        new_position: Coordinate,
    ) -> (
        UserStatus,
        Option<StatusTransition>,
    ) {
        let previous_status =
            self.current_status;


        let new_status =
            self.update_position(
                new_position
            );


        let transition =
            if previous_status
                != new_status
            {
                Some(
                    StatusTransition {
                        from:
                            previous_status,

                        to:
                            new_status,
                    }
                )
            } else {
                None
            };


        (
            new_status,
            transition,
        )
    }


    /*
     * Verifica se il client non invia
     * più aggiornamenti entro il timeout.
     */
    pub fn check_disconnected(
        &mut self,
        timeout: Duration,
    ) -> UserStatus {
        let now =
            Instant::now();


        if now
            .duration_since(
                self.last_position_received_time
            )
            >= timeout
        {
            self.current_status =
                UserStatus::Disconnected;

            /*
             * Se il client non comunica più,
             * liberiamo anche la ownership del tracking.
             *
             * In questo modo un'altra istanza
             * dello stesso utente potrà riprendere
             * il trip senza crearne uno nuovo.
             */ 
            self.tracking_owner_instance_id =
                None;    
        }


        self.current_status
    }


    /*
     * Come check_disconnected(),
     * ma restituisce anche l'eventuale
     * transizione prodotta.
     */
    pub fn check_disconnected_with_transition(
        &mut self,
        timeout: Duration,
    ) -> (
        UserStatus,
        Option<StatusTransition>,
    ) {
        let previous_status =
            self.current_status;


        let new_status =
            self.check_disconnected(
                timeout
            );


        let transition =
            if previous_status
                != new_status
            {
                Some(
                    StatusTransition {
                        from:
                            previous_status,

                        to:
                            new_status,
                    }
                )
            } else {
                None
            };


        (
            new_status,
            transition,
        )
    }
}


/*
 * Stato runtime globale del server.
 */
#[derive(Debug, Default)]
pub struct ServerState {
    /*
     * Lo UUID dell'utente viene utilizzato
     * direttamente come chiave.
     */
    pub connected_users:
        HashMap<
            Uuid,
            ConnectedUser,
        >,
}


impl ServerState {

    pub fn new() -> Self {
        Self {
            connected_users:
                HashMap::new(),
        }
    }


    /*
     * Recupera lo stato runtime dell'utente.
     *
     * Se non è ancora presente,
     * crea una nuova entry DISCONNECTED.
     */
    pub fn get_or_create_user(
        &mut self,
        user_id: Uuid,
    ) -> &mut ConnectedUser {
        self.connected_users
            .entry(
                user_id
            )
            .or_insert_with(
                ConnectedUser::new
            )
    }


    /*
     * Controlla tutti gli utenti runtime
     * e restituisce soltanto le vere
     * transizioni verso DISCONNECTED.
     */
    pub fn check_disconnected_users_with_transitions(
        &mut self,
        timeout: Duration,
    ) -> Vec<(
        Uuid,
        StatusTransition,
    )> {
        let mut transitions =
            Vec::new();


        for (
            user_id,
            user,
        ) in self
            .connected_users
            .iter_mut()
        {
            let (
                _,
                transition,
            ) =
                user
                    .check_disconnected_with_transition(
                        timeout
                    );


            if let Some(
                transition
            ) = transition
            {
                transitions.push(
                    (
                        *user_id,
                        transition,
                    )
                );
            }
        }


        transitions
    }
}


#[cfg(test)]
mod tests {
    use super::*;


    fn test_uuid(
        value: u128,
    ) -> Uuid {
        Uuid::from_u128(
            value
        )
    }


    #[test]
    fn new_user_starts_disconnected() {
        let user =
            ConnectedUser::new();


        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );

        assert_eq!(
            user.current_trip_id,
            None
        );

        assert_eq!(
            user.last_position,
            None
        );
    }


    #[test]
    fn first_position_sets_moving() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        let status =
            user.update_position(
                position
            );


        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(position)
        );
    }


    #[test]
    fn first_position_generates_disconnected_to_moving_transition() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        let (
            status,
            transition,
        ) =
            user
                .update_position_with_transition(
                    position
                );


        assert_eq!(
            status,
            UserStatus::Moving
        );


        assert_eq!(
            transition,
            Some(
                StatusTransition {
                    from:
                        UserStatus::Disconnected,

                    to:
                        UserStatus::Moving,
                }
            )
        );
    }


    #[test]
    fn changed_position_keeps_user_moving() {
        let mut user =
            ConnectedUser::new();


        let first =
            Coordinate::new(
                45.0703,
                7.6869,
            );

        let second =
            Coordinate::new(
                45.0704,
                7.6870,
            );


        user.update_position(
            first
        );


        let status =
            user.update_position(
                second
            );


        assert_eq!(
            status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(second)
        );
    }


    #[test]
    fn moving_to_moving_does_not_generate_transition() {
        let mut user =
            ConnectedUser::new();


        let first =
            Coordinate::new(
                45.0703,
                7.6869,
            );

        let second =
            Coordinate::new(
                45.0704,
                7.6870,
            );


        user.update_position(
            first
        );


        let (
            status,
            transition,
        ) =
            user
                .update_position_with_transition(
                    second
                );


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
    fn unchanged_position_before_three_minutes_keeps_user_moving() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        let status =
            user.update_position(
                position
            );


        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn unchanged_position_for_three_minutes_sets_stopped() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_change_time =
            Instant::now()
                - Duration::from_secs(
                    181
                );


        let status =
            user.update_position(
                position
            );


        assert_eq!(
            status,
            UserStatus::Stopped
        );
    }


    #[test]
    fn moving_to_stopped_generates_transition() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_change_time =
            Instant::now()
                - Duration::from_secs(
                    181
                );


        let (
            status,
            transition,
        ) =
            user
                .update_position_with_transition(
                    position
                );


        assert_eq!(
            status,
            UserStatus::Stopped
        );


        assert_eq!(
            transition,
            Some(
                StatusTransition {
                    from:
                        UserStatus::Moving,

                    to:
                        UserStatus::Stopped,
                }
            )
        );
    }


    #[test]
    fn stopped_user_becomes_moving_when_position_changes() {
        let mut user =
            ConnectedUser::new();


        let first =
            Coordinate::new(
                45.0703,
                7.6869,
            );

        let second =
            Coordinate::new(
                45.0704,
                7.6870,
            );


        user.update_position(
            first
        );


        user.last_position_change_time =
            Instant::now()
                - Duration::from_secs(
                    181
                );


        user.update_position(
            first
        );


        assert_eq!(
            user.current_status,
            UserStatus::Stopped
        );


        let status =
            user.update_position(
                second
            );


        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn stopped_to_moving_generates_transition() {
        let mut user =
            ConnectedUser::new();


        let first =
            Coordinate::new(
                45.0703,
                7.6869,
            );

        let second =
            Coordinate::new(
                45.0704,
                7.6870,
            );


        user.update_position(
            first
        );


        user.last_position_change_time =
            Instant::now()
                - Duration::from_secs(
                    181
                );


        user.update_position(
            first
        );


        let (
            status,
            transition,
        ) =
            user
                .update_position_with_transition(
                    second
                );


        assert_eq!(
            status,
            UserStatus::Moving
        );


        assert_eq!(
            transition,
            Some(
                StatusTransition {
                    from:
                        UserStatus::Stopped,

                    to:
                        UserStatus::Moving,
                }
            )
        );
    }


    #[test]
    fn user_becomes_disconnected_after_timeout() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_received_time =
            Instant::now()
                - Duration::from_secs(
                    41
                );


        let status =
            user.check_disconnected(
                Duration::from_secs(
                    40
                )
            );


        assert_eq!(
            status,
            UserStatus::Disconnected
        );
    }


    #[test]
    fn user_does_not_disconnect_before_timeout() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_received_time =
            Instant::now()
                - Duration::from_secs(
                    20
                );


        let status =
            user.check_disconnected(
                Duration::from_secs(
                    40
                )
            );


        assert_eq!(
            status,
            UserStatus::Moving
        );
    }


    #[test]
    fn timeout_generates_moving_to_disconnected_transition() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_received_time =
            Instant::now()
                - Duration::from_secs(
                    41
                );


        let (
            status,
            transition,
        ) =
            user
                .check_disconnected_with_transition(
                    Duration::from_secs(
                        40
                    )
                );


        assert_eq!(
            status,
            UserStatus::Disconnected
        );


        assert_eq!(
            transition,
            Some(
                StatusTransition {
                    from:
                        UserStatus::Moving,

                    to:
                        UserStatus::Disconnected,
                }
            )
        );
    }


    /*
     * Caso importante:
     *
     * il client si disconnette e successivamente
     * riprende a inviare la stessa coordinata.
     *
     * La ricezione della posizione deve comunque
     * provocare DISCONNECTED -> MOVING.
     */
    #[test]
    fn disconnected_user_receiving_same_position_becomes_moving() {
        let mut user =
            ConnectedUser::new();


        let position =
            Coordinate::new(
                45.0703,
                7.6869,
            );


        user.update_position(
            position
        );


        user.last_position_received_time =
            Instant::now()
                - Duration::from_secs(
                    41
                );


        user.check_disconnected(
            Duration::from_secs(
                40
            )
        );


        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );


        let (
            status,
            transition,
        ) =
            user
                .update_position_with_transition(
                    position
                );


        assert_eq!(
            status,
            UserStatus::Moving
        );


        assert_eq!(
            transition,
            Some(
                StatusTransition {
                    from:
                        UserStatus::Disconnected,

                    to:
                        UserStatus::Moving,
                }
            )
        );
    }


    #[test]
    fn reset_for_new_trip_clears_previous_runtime_state() {
        let mut user =
            ConnectedUser::new();


        let old_trip =
            test_uuid(
                1
            );

        let new_trip =
            test_uuid(
                2
            );


        user.reset_for_new_trip(
            old_trip
        );


        user.update_position(
            Coordinate::new(
                45.0703,
                7.6869,
            )
        );


        assert_eq!(
            user.current_status,
            UserStatus::Moving
        );


        user.reset_for_new_trip(
            new_trip
        );


        assert_eq!(
            user.current_trip_id,
            Some(new_trip)
        );

        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );

        assert_eq!(
            user.last_position,
            None
        );
    }


    #[test]
    fn reset_after_trip_clears_all_trip_runtime_state() {
        let mut user =
            ConnectedUser::new();


        let trip_id =
            test_uuid(
                1
            );


        user.reset_for_new_trip(
            trip_id
        );


        user.update_position(
            Coordinate::new(
                45.0703,
                7.6869,
            )
        );


        user.reset_after_trip();


        assert_eq!(
            user.current_trip_id,
            None
        );

        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );

        assert_eq!(
            user.last_position,
            None
        );
    }


    #[test]
    fn server_state_creates_user_when_needed() {
        let mut state =
            ServerState::new();


        let user_id =
            test_uuid(
                1
            );


        let user =
            state.get_or_create_user(
                user_id
            );


        assert_eq!(
            user.current_status,
            UserStatus::Disconnected
        );


        assert!(
            state
                .connected_users
                .contains_key(
                    &user_id
                )
        );
    }


    #[test]
    fn server_state_updates_existing_user() {
        let mut state =
            ServerState::new();


        let user_id =
            test_uuid(
                1
            );


        let first =
            Coordinate::new(
                45.0703,
                7.6869,
            );

        let second =
            Coordinate::new(
                45.0704,
                7.6870,
            );


        {
            let user =
                state.get_or_create_user(
                    user_id
                );

            user.update_position(
                first
            );
        }


        {
            let user =
                state.get_or_create_user(
                    user_id
                );

            user.update_position(
                second
            );
        }


        let user =
            state
                .connected_users
                .get(
                    &user_id
                )
                .unwrap();


        assert_eq!(
            user.current_status,
            UserStatus::Moving
        );

        assert_eq!(
            user.last_position,
            Some(second)
        );
    }


    #[test]
    fn server_state_marks_inactive_users_as_disconnected() {
        let mut state =
            ServerState::new();


        let user_id =
            test_uuid(
                1
            );


        {
            let user =
                state.get_or_create_user(
                    user_id
                );


            user.update_position(
                Coordinate::new(
                    45.0703,
                    7.6869,
                )
            );


            user.last_position_received_time =
                Instant::now()
                    - Duration::from_secs(
                        41
                    );
        }


        let transitions =
            state
                .check_disconnected_users_with_transitions(
                    Duration::from_secs(
                        40
                    )
                );


        assert_eq!(
            transitions.len(),
            1
        );


        assert_eq!(
            state
                .connected_users
                .get(
                    &user_id
                )
                .unwrap()
                .current_status,
            UserStatus::Disconnected
        );
    }


    #[test]
    fn status_has_canonical_database_representation() {
        assert_eq!(
            UserStatus::Disconnected
                .as_db_str(),
            "DISCONNECTED"
        );

        assert_eq!(
            UserStatus::Moving
                .as_db_str(),
            "MOVING"
        );

        assert_eq!(
            UserStatus::Stopped
                .as_db_str(),
            "STOPPED"
        );
    }
}