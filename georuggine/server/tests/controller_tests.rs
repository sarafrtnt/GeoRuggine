//! Verifica delle autorizzazioni dei veri metodi gRPC senza PostgreSQL attivo.
//! Le richieste non autorizzate devono essere rifiutate prima di interrogare il DB.

use std::{sync::Arc, time::{SystemTime, UNIX_EPOCH}};

use jsonwebtoken::{encode, EncodingKey, Header};
use sqlx::postgres::PgPoolOptions;
use tokio::sync::{broadcast, Mutex};
use tonic::{Code, Request, Status};
use uuid::Uuid;

use proto::georuggine::{
    GetDriversRequest, GetMessagesToServerRequest, SendBroadcastMessageRequest,
    SendDirectMessageRequest, SubscribeStatsRequest, UserStatsRequest,
    geo_ruggine_service_server::GeoRuggineService,
};
use server::{
    controllers::georuggine_controller::GeoRuggineController,
    domain::state::ServerState,
    repositories::{message_repository::MessageRepository, position_repository::PositionRepository,
        status_repository::StatusRepository, trip_repository::TripRepository,
        user_repository::UserRepository},
    services::{auth_service::{AuthService, Claims}, message_service::MessageService,
        stats_service::StatsService, tracking_service::TrackingService, trip_service::TripService},
};

const SECRET: &str = "test-only-jwt-secret-do-not-use-in-production";

fn test_controller() -> GeoRuggineController {
    // Pool lazy: i test non richiedono un database avviato.
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://test:test@127.0.0.1:5432/georuggine_test")
        .expect("URL PostgreSQL di test valido");
    let users = UserRepository::new(pool.clone());
    let trips = TripRepository::new(pool.clone());
    let positions = PositionRepository::new(pool.clone());
    let statuses = StatusRepository::new(pool.clone());
    let messages = MessageRepository::new(pool.clone());
    let (stats_tx, _) = broadcast::channel(16);

    GeoRuggineController::new(
        Arc::new(Mutex::new(ServerState::new())),
        Arc::new(AuthService::new(users.clone(), SECRET.to_owned())),
        users.clone(),
        Arc::new(TripService::new(trips.clone())),
        Arc::new(TrackingService::new(pool, positions.clone(), statuses.clone())),
        Arc::new(StatsService::new(trips, positions, statuses)),
        Arc::new(MessageService::new(messages, users)),
        stats_tx,
    )
}

fn driver_token() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as usize;
    let claims = Claims {
        sub: "driver-di-test".to_owned(),
        uid: Uuid::new_v4().to_string(),
        role: "DRIVER".to_owned(),
        iat: now,
        exp: now + 3600,
    };
    encode(&Header::default(), &claims, &EncodingKey::from_secret(SECRET.as_bytes()))
        .expect("JWT di test valido")
}

fn driver_request<T>(payload: T) -> Request<T> {
    let mut request = Request::new(payload);
    request.metadata_mut().insert(
        "authorization",
        format!("Bearer {}", driver_token()).parse().unwrap(),
    );
    request
}

fn verify_error(error: Status, expected: Code) {
    assert_eq!(error.code(), expected, "Errore gRPC inatteso: {error}");
}

#[tokio::test]
async fn driver_cannot_list_drivers() {
    let result = test_controller().get_drivers(driver_request(GetDriversRequest::default())).await;
    verify_error(result.err().expect("DRIVER non deve vedere tutti gli utenti"), Code::PermissionDenied);
}

#[tokio::test]
async fn driver_cannot_read_another_user_stats() {
    let request = UserStatsRequest { user_id: Uuid::new_v4().to_string(), ..Default::default() };
    let result = test_controller().get_user_stats(driver_request(request)).await;
    verify_error(result.err().expect("DRIVER non deve leggere statistiche altrui"), Code::PermissionDenied);
}

#[tokio::test]
async fn driver_cannot_subscribe_to_another_user_stats() {
    let request = SubscribeStatsRequest { user_id: Uuid::new_v4().to_string(), ..Default::default() };
    let result = test_controller().subscribe_stats(driver_request(request)).await;
    verify_error(result.err().expect("DRIVER non deve sottoscrivere statistiche altrui"), Code::PermissionDenied);
}

#[tokio::test]
async fn driver_cannot_send_broadcast() {
    let result = test_controller().send_broadcast_message(
        driver_request(SendBroadcastMessageRequest::default())
    ).await;
    verify_error(result.err().expect("DRIVER non può inviare broadcast"), Code::PermissionDenied);
}

#[tokio::test]
async fn driver_cannot_send_admin_direct_message() {
    let result = test_controller().send_direct_message(
        driver_request(SendDirectMessageRequest::default())
    ).await;
    verify_error(result.err().expect("DRIVER non può inviare messaggi ADMIN"), Code::PermissionDenied);
}

#[tokio::test]
async fn driver_cannot_read_messages_to_server() {
    let result = test_controller().get_messages_to_server(
        driver_request(GetMessagesToServerRequest::default())
    ).await;
    verify_error(result.err().expect("DRIVER non può leggere messaggi ADMIN"), Code::PermissionDenied);
}

#[tokio::test]
async fn missing_token_is_unauthenticated() {
    let result = test_controller().get_drivers(Request::new(GetDriversRequest::default())).await;
    verify_error(result.err().expect("Token mancante deve essere rifiutato"), Code::Unauthenticated);
}

#[tokio::test]
async fn invalid_token_is_unauthenticated() {
    let mut request = Request::new(GetDriversRequest::default());
    request.metadata_mut().insert("authorization", "Bearer invalid.jwt.token".parse().unwrap());
    let result = test_controller().get_drivers(request).await;
    verify_error(result.err().expect("Token errato deve essere rifiutato"), Code::Unauthenticated);
}

