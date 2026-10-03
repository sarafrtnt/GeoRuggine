mod auth;
mod db;
mod state;

use std::sync::Arc;

use tokio::sync::Mutex;
use tonic::{transport::Server, Request, Response, Status};

use proto::georuggine::{
    geo_ruggine_service_server::{
        GeoRuggineService,
        GeoRuggineServiceServer,
    },
    Ack,
    EndTripRequest,
    LoginRequest,
    LoginResponse,
    PositionUpdate,
    RegisterRequest,
    RegisterResponse,
    StartTripRequest,
    StartTripResponse,
};

use state::{
    Coordinate,
    ServerState,
};

#[derive(Clone)]
struct GeoRuggineServer {
    state: Arc<Mutex<ServerState>>,
}

#[tonic::async_trait]
impl GeoRuggineService for GeoRuggineServer {
    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let data = request.into_inner();

        println!("Richiesta di registrazione ricevuta");
        println!("Username: {}", data.username);

        let response = RegisterResponse {
            success: true,
            message: "Registrazione riuscita".to_string(),
            user_id: 1,
        };

        Ok(Response::new(response))
    }

    async fn login(
        &self,
        _request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        Ok(Response::new(LoginResponse {
            success: true,
            message: "Login riuscito".to_string(),
            user_id: 1,
            session_token: "fake-token".to_string(),
        }))
    }

    async fn start_trip(
        &self,
        _request: Request<StartTripRequest>,
    ) -> Result<Response<StartTripResponse>, Status> {
        Ok(Response::new(StartTripResponse {
            success: true,
            message: "Trip iniziato".to_string(),
            trip_id: 1,
        }))
    }

    async fn send_position(
        &self,
        request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {
        let data = request.into_inner();

        let coordinate = Coordinate::new(
            data.latitude,
            data.longitude,
        );

        /*
         * TEMPORANEO:
         * usiamo trip_id come identificatore dell'utente
         * finché non sarà completata la gestione:
         *
         * session_token -> user_id (ASIA) 
         *
         * trip_id e user_id NON sono la stessa cosa.
         */
        let user_id = data.trip_id;

        let mut state = self.state.lock().await;

        let status = state.update_user_position(
            user_id,
            coordinate,
        );

        println!(
            "Posizione ricevuta - user_id: {}, lat: {}, long: {}, stato: {:?}",
            user_id,
            data.latitude,
            data.longitude,
            status
        );

        Ok(Response::new(Ack {
            success: true,
            message: format!(
                "Posizione ricevuta. Stato: {:?}",
                status
            ),
        }))
    }

    async fn end_trip(
        &self,
        _request: Request<EndTripRequest>,
    ) -> Result<Response<Ack>, Status> {
        Ok(Response::new(Ack {
            success: true,
            message: "Trip terminato".to_string(),
        }))
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = "127.0.0.1:50051".parse()?;

    let state = Arc::new(
        Mutex::new(
            ServerState::new()
        )
    );

    let service = GeoRuggineServer {
        state,
    };

    println!("Server avviato su {}", address);

    /*
     * PROVA TEMPORANEA DI CONNESSIONE AL DATABASE
     * E CREAZIONE DI UN UTENTE.
     *
     * Questa parte verrà poi rimossa quando Register/Login
     * saranno realmente collegati al DB.
     */

    let conn = db::open_connection()?;

    let hash = auth::hash_password("password")?;

    println!("Hash generato: {}", hash);

    let user_id = db::create_user(
        &conn,
        "claudia_test",
        &hash,
    )?;

    println!("Utente creato con ID: {}", user_id);

    if let Some((id, stored_hash)) =
        db::find_user_by_username(
            &conn,
            "claudia_test",
        )?
    {
        println!("Utente trovato: {}", id);

        let valid = auth::verify_password(
            "password",
            &stored_hash,
        )?;

        println!("Password corretta: {}", valid);
    }

    Server::builder()
        .add_service(
            GeoRuggineServiceServer::new(service)
        )
        .serve(address)
        .await?;

    Ok(())
}