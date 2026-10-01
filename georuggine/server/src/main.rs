mod auth;
mod db;

use tonic::{transport::Server, Request, Response, Status};

use proto::georuggine::{
    geo_ruggine_service_server::{GeoRuggineService, GeoRuggineServiceServer},
    RegisterRequest,
    RegisterResponse,
    LoginRequest,
    LoginResponse,
    StartTripRequest,
    StartTripResponse,
    PositionUpdate,
    EndTripRequest,
    Ack,
};

#[derive(Default)]
struct GeoRuggineServer {}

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
        _request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {

        Ok(Response::new(Ack {
            success: true,
            message: "Posizione ricevuta".to_string(),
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

    let service = GeoRuggineServer::default();
    println!("Server avviato su {}", address);

    // prova di connessione al database e creazione di un utente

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
        db::find_user_by_username(&conn, "claudia_test")?
    {
        println!("Utente trovato: {}", id);

        let valid = auth::verify_password(
            "password",
            &stored_hash,
        )?;

        println!("Password corretta: {}", valid);
    }


    //------

    Server::builder()
        .add_service(GeoRuggineServiceServer::new(service))
        .serve(address)
        .await?;

    Ok(())
}
