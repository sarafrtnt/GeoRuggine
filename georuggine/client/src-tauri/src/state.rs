use std::sync::Arc;

use tokio::{
    sync::Mutex,
    task::JoinHandle,
};

use crate::{
    database::connection::LocalDatabase,
    network::client::NetworkClient,
};


#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    serde::Serialize,
)]
pub struct Coordinate {
    pub latitude: f64,
    pub longitude: f64,
}


impl Coordinate {
    pub fn new(
        latitude: f64,
        longitude: f64,
    ) -> Self {
        Self {
            latitude,
            longitude,
        }
    }
}


#[derive(
    Debug,
    Clone,
    serde::Serialize,
)]
pub struct ClientState {

    // JWT restituito dal Login.
    pub token:
        Option<String>,

    // Username associato alla sessione corrente.
    pub username:
        Option<String>,

    // Ruolo dell'utente autenticato.
    pub role:
        Option<String>,

    // UUID del trip corrente.
    pub current_trip_id:
        Option<String>,

    // Ultima posizione simulata/inviata.
    pub current_position:
        Coordinate,

    // Stato mostrato dalla UI.
    // La macchina a stati autorevole rimane sul server.
    pub status:
        String,
}


impl ClientState {

    pub fn new(
        start_position: Coordinate,
    ) -> Self {

        Self {
            token: None,
            username: None,
            role: None,
            current_trip_id: None,
            current_position:
                start_position,
            status:
                "DISCONNECTED"
                    .to_string(),
        }
    }


    pub fn set_session(
        &mut self,
        username: String,
        token: String,
        role: String,
    ) {
        self.username =
            Some(username);

        self.token =
            Some(token);

        self.role =
            Some(role);
    }


    pub fn clear_session(
        &mut self,
    ) {
        self.token = None;
        self.username = None;
        self.role = None;
        self.current_trip_id = None;

        self.status =
            "DISCONNECTED"
                .to_string();
    }


    pub fn start_trip(
        &mut self,
        trip_id: String,
    ) {
        self.current_trip_id =
            Some(trip_id);
    }


    pub fn end_trip(
        &mut self,
    ) {
        self.current_trip_id = None;

        self.status =
            "DISCONNECTED"
                .to_string();
    }


    pub fn update_position(
        &mut self,
        position: Coordinate,
    ) {
        self.current_position =
            position;
    }


    pub fn update_status(
        &mut self,
        status: String,
    ) {
        self.status =
            status;
    }


    pub fn is_authenticated(
        &self,
    ) -> bool {
        self.token.is_some()
    }
}


// Stato globale gestito da Tauri.
//
// Contiene:
// - lo stato della sessione/client;
// - la connessione gRPC verso il server;
// - lo stato globale della disponibilità del server;
// - i task asincroni di tracking, messaggistica e monitor connessione;
// - il database locale;
// - l'identificativo persistente dell'installazione.
//
pub struct AppState {

    pub client:
        Arc<Mutex<ClientState>>,

    pub network:
        Arc<
            Mutex<
                Option<NetworkClient>
            >
        >,

    /*
     * Unica fonte di verità lato backend
     * sulla raggiungibilità del server.
     *
     * false = server non raggiungibile
     * true  = server raggiungibile
     */
    pub server_connected:
        Arc<Mutex<bool>>,

    pub tracking_task:
        Arc<
            Mutex<
                Option<JoinHandle<()>>
            >
        >,

    pub message_task:
        Arc<
            Mutex<
                Option<JoinHandle<()>>
            >
        >,

    /*
     * Questo task non viene più usato soltanto
     * per la recovery iniziale.
     *
     * Diventa il monitor permanente della
     * disponibilità del server.
     */
    pub reconnect_task:
        Arc<
            Mutex<
                Option<JoinHandle<()>>
            >
        >,

    pub database:
        Arc<
            Mutex<
                Option<LocalDatabase>
            >
        >,

    pub client_instance_id:
        String,
}


impl AppState {

    pub fn new(
        start_position: Coordinate,
        client_instance_id: String,
        database: LocalDatabase,
    ) -> Self {

        Self {
            client:
                Arc::new(
                    Mutex::new(
                        ClientState::new(
                            start_position
                        )
                    )
                ),

            network:
                Arc::new(
                    Mutex::new(None)
                ),

            server_connected:
                Arc::new(
                    Mutex::new(false)
                ),

            tracking_task:
                Arc::new(
                    Mutex::new(None)
                ),

            message_task:
                Arc::new(
                    Mutex::new(None)
                ),

            reconnect_task:
                Arc::new(
                    Mutex::new(None)
                ),

            database:
                Arc::new(
                    Mutex::new(
                        Some(database)
                    )
                ),

            client_instance_id,
        }
    }
}