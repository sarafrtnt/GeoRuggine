use std::sync::Arc;

use tokio::{
    sync::Mutex,
    task::JoinHandle,
};

use uuid::Uuid;

use crate::network::client::NetworkClient;


#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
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


#[derive(Debug, Clone, serde::Serialize)]
pub struct ClientState {
    // JWT restituito dal Login.
    pub token: Option<String>,

    // Username associato alla sessione corrente.
    pub username: Option<String>,

    // Ruolo dell'utente autenticato.
    pub role: Option<String>,

    // UUID del trip corrente.
    pub current_trip_id: Option<String>,

    // Ultima posizione simulata/inviata.
    pub current_position: Coordinate,

    // Stato mostrato dalla UI.
    // La macchina a stati autorevole rimane sul server.
    pub status: String,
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
            current_position: start_position,
            status: "DISCONNECTED".to_string(),
        }
    }


    pub fn set_session(
        &mut self,
        username: String,
        token: String,
        role: String,
    ) {
        self.username = Some(username);
        self.token = Some(token);
        self.role = Some(role);
    }


    pub fn clear_session(
        &mut self,
    ) {
        self.token = None;
        self.username = None;
        self.role = None;
        self.current_trip_id = None;
        self.status =
            "DISCONNECTED".to_string();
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
            "DISCONNECTED".to_string();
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
        self.status = status;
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
// - l'identificativo univoco di questa istanza client;
// - l'eventuale task di tracking attivo.
//
// Il client_instance_id viene generato una sola volta
// all'avvio del processo Tauri e rimane invariato
// per tutta la durata dell'istanza.
pub struct AppState {
    pub client:
        Arc<Mutex<ClientState>>,

    pub network:
        Arc<Mutex<Option<NetworkClient>>>,

    pub tracking_task:
        Arc<Mutex<Option<JoinHandle<()>>>>,

    pub message_task:
    Arc<Mutex<Option<JoinHandle<()>>>>,

    pub client_instance_id:
        String,
}


impl AppState {
    pub fn new(
        start_position: Coordinate,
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

            tracking_task:
                Arc::new(
                    Mutex::new(None)
                ),

            message_task:
                Arc::new(
                    Mutex::new(None)
                ),

            client_instance_id:
                Uuid::new_v4()
                    .to_string(),
        }
    }
}