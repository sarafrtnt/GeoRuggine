mod auth;
mod db;
mod state;

use std::{
    collections::HashMap,
    sync::Arc,
    time::Duration,
};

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
    sessions: Arc<Mutex<HashMap<String, i64>>>,
}

fn generate_session_token() -> String {
    format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    )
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

        if data.username.trim().is_empty() || data.password.is_empty() {
            return Ok(Response::new(RegisterResponse {
                success: false,
                message: "Username e password non possono essere vuoti".to_string(),
                user_id: 0,
            }));
        }

        let conn = db::open_connection()
            .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        let existing_user = db::find_user_by_username(
            &conn,
            &data.username,
        )
        .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        if existing_user.is_some() {
            return Ok(Response::new(RegisterResponse {
                success: false,
                message: "Username già esistente".to_string(),
                user_id: 0,
            }));
        }

        let hash = auth::hash_password(&data.password)
            .map_err(|e| Status::internal(format!("Errore hashing password: {}", e)))?;

        let user_id = db::create_user(
            &conn,
            &data.username,
            &hash,
        )
        .map_err(|e| Status::internal(format!("Errore creazione utente: {}", e)))?;

        println!(
            "Utente {} registrato con ID {}",
            data.username,
            user_id
        );

        Ok(Response::new(RegisterResponse {
            success: true,
            message: "Registrazione riuscita".to_string(),
            user_id,
        }))
    }

    async fn login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let data = request.into_inner();

        println!("Richiesta di login ricevuta");
        println!("Username: {}", data.username);

        if data.username.trim().is_empty() || data.password.is_empty() {
            return Ok(Response::new(LoginResponse {
                success: false,
                message: "Username e password non possono essere vuoti".to_string(),
                user_id: 0,
                session_token: String::new(),
            }));
        }

        let conn = db::open_connection()
            .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        let user = db::find_user_by_username(
            &conn,
            &data.username,
        )
        .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        let Some((user_id, stored_hash)) = user else {
            return Ok(Response::new(LoginResponse {
                success: false,
                message: "Utente non trovato".to_string(),
                user_id: 0,
                session_token: String::new(),
            }));
        };

        let valid_password = auth::verify_password(
            &data.password,
            &stored_hash,
        )
        .map_err(|e| Status::internal(format!("Errore verifica password: {}", e)))?;

        if !valid_password {
            return Ok(Response::new(LoginResponse {
                success: false,
                message: "Password errata".to_string(),
                user_id: 0,
                session_token: String::new(),
            }));
        }

        let session_token = generate_session_token();

        {
            let mut sessions = self.sessions.lock().await;

            sessions.insert(
                session_token.clone(),
                user_id,
            );
        }

        println!(
            "Login riuscito per utente {} con ID {}",
            data.username,
            user_id
        );

        Ok(Response::new(LoginResponse {
            success: true,
            message: "Login riuscito".to_string(),
            user_id,
            session_token,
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

        // Ricaviamo lo user_id reale dal session_token.
        let user_id = {
            let sessions = self.sessions.lock().await;

            match sessions.get(&data.session_token) {
                Some(user_id) => *user_id,
                None => {
                    return Err(Status::unauthenticated(
                        "Sessione non valida o scaduta"
                    ));
                }
            }
        };

        let mut state = self.state.lock().await;

        let user = state.get_or_create_user(user_id);

        // Associazione tra utente e viaggio corrente.
        user.current_trip_id = Some(data.trip_id);

        let status = user.update_position(coordinate);

        println!(
            "Posizione ricevuta - user_id: {}, trip_id: {}, lat: {}, long: {}, stato: {:?}",
            user_id,
            data.trip_id,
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

    let sessions = Arc::new(
        Mutex::new(
            HashMap::new()
        )
    );

    /*
     * Copia dell'Arc che punta allo stesso ServerState.
     * Viene usata dal task periodico che controlla
     * se qualche client ha smesso di inviare posizioni.
     */
    let state_for_watchdog = Arc::clone(&state);

    tokio::spawn(async move {
        // Il controllo viene eseguito ogni 5 secondi.
        let mut interval =
            tokio::time::interval(Duration::from_secs(5));

        loop {
            interval.tick().await;

            let mut state = state_for_watchdog.lock().await;

            /*
             * Le posizioni sono attese ogni 30 secondi.
             * Usiamo 40 secondi come timeout per lasciare
             * una piccola tolleranza a ritardi di rete
             * o scheduling.
             */
            state.check_disconnected_users(
                Duration::from_secs(40)
            );
        }
    });

    let service = GeoRuggineServer {
        state,
        sessions,
    };

    println!("Server avviato su {}", address);

    Server::builder()
        .add_service(
            GeoRuggineServiceServer::new(service)
        )
        .serve(address)
        .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_session_token_is_not_empty() {
        let token = generate_session_token();

        assert!(!token.is_empty());
    }

    #[test]
    fn generated_session_tokens_are_different() {
        let token1 = generate_session_token();
        let token2 = generate_session_token();

        assert_ne!(token1, token2);
    }
}