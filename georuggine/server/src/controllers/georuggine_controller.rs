use std::sync::Arc;

use tokio::sync::Mutex;
use tonic::{
    Request,
    Response,
    Status,
};
use uuid::Uuid;

use proto::georuggine::{
    geo_ruggine_service_server::GeoRuggineService,
    Ack,
    EndTripRequest,
    GetMyMessagesRequest,
    LoginRequest,
    LoginResponse,
    MessagesResponse,
    PositionUpdate,
    RegisterRequest,
    RegisterResponse,
    SendBroadcastMessageRequest,
    SendDirectMessageRequest,
    SendMessageToServerRequest,
    SubscribeMessagesRequest,
    GetMessagesToServerRequest,
    StartTripRequest,
    StartTripResponse,
    StatsRequest,
    StatsResponse,
    UserStatsRequest,
    GetActiveTripRequest,
    GetActiveTripResponse,
    GetDriversRequest,
    GetDriversResponse,
    DriverInfo,
};

use super::message_controller::MessageStream;

use crate::{
    domain::state::ServerState,
    repositories::user_repository::UserRepository,
    services::{
        auth_service::{
            AuthService,
            Claims,
        },
        message_service::MessageService,
        stats_service::StatsService,
        tracking_service::TrackingService,
        trip_service::TripService,
    },
};


#[derive(Clone)]
pub struct GeoRuggineController {
    pub state: Arc<Mutex<ServerState>>,

    pub auth_service: Arc<AuthService>,

    pub user_repository: UserRepository,

    pub trip_service: Arc<TripService>,

    pub tracking_service: Arc<TrackingService>,

    pub stats_service: Arc<StatsService>,

    pub message_service: Arc<MessageService>,
}


impl GeoRuggineController {
    pub fn new(
        state: Arc<Mutex<ServerState>>,
        auth_service: Arc<AuthService>,
        user_repository: UserRepository,
        trip_service: Arc<TripService>,
        tracking_service: Arc<TrackingService>,
        stats_service: Arc<StatsService>,
        message_service: Arc<MessageService>,
    ) -> Self {
        Self {
            state,
            auth_service,
            user_repository,
            trip_service,
            tracking_service,
            stats_service,
            message_service,
        }
    }


    /*
     * Estrae il token JWT dalle metadata gRPC.
     *
     * Formato atteso:
     *
     * authorization: Bearer <token>
     */
    fn get_token_from_request<T>(
        request: &Request<T>,
    ) -> Result<&str, Status> {
        let authorization =
            request
                .metadata()
                .get("authorization")
                .ok_or_else(|| {
                    Status::unauthenticated(
                        "Missing authorization token"
                    )
                })?
                .to_str()
                .map_err(|_| {
                    Status::unauthenticated(
                        "Invalid authorization token"
                    )
                })?;


        authorization
            .strip_prefix("Bearer ")
            .ok_or_else(|| {
                Status::unauthenticated(
                    "Invalid authorization format"
                )
            })
    }


    /*
     * Verifica il JWT e restituisce
     * tutti i Claims.
     */
    pub(crate) fn get_claims_from_request<T>(
        &self,
        request: &Request<T>,
    ) -> Result<Claims, Status> {
        let token =
            Self::get_token_from_request(
                request
            )?;


        self.auth_service
            .verify_token(
                token
            )
            .map_err(|error| {
                Status::unauthenticated(
                    error.to_string()
                )
            })
    }


    /*
     * Estrae lo user_id dal JWT.
     */
    pub(crate) fn get_user_id_from_request<T>(
        &self,
        request: &Request<T>,
    ) -> Result<Uuid, Status> {
        let claims =
            self.get_claims_from_request(
                request
            )?;


        Uuid::parse_str(
            &claims.uid
        )
        .map_err(|_| {
            Status::unauthenticated(
                "Invalid user id in token"
            )
        })
    }


    /*
     * Verifica che il richiedente
     * sia un amministratore.
     *
     * Restituisce anche i Claims,
     * così il chiamante può riutilizzarli
     * senza verificare nuovamente il JWT.
     */
    pub(crate) fn require_admin<T>(
        &self,
        request: &Request<T>,
    ) -> Result<Claims, Status> {
        let claims =
            self.get_claims_from_request(
                request
            )?;


        if !claims
            .role
            .eq_ignore_ascii_case(
                "ADMIN"
            )
        {
            return Err(
                Status::permission_denied(
                    "Operazione riservata all'amministratore"
                )
            );
        }


        Ok(
            claims
        )
    }


    /*
     * Converte una stringa UUID
     * ricevuta tramite protobuf.
     */
    pub(crate) fn parse_uuid(
        value: &str,
        field_name: &str,
    ) -> Result<Uuid, Status> {
        Uuid::parse_str(
            value
        )
        .map_err(|_| {
            Status::invalid_argument(
                format!(
                    "{} non valido",
                    field_name
                )
            )
        })
    }
}


/*
 * Implementazione del servizio gRPC.
 *
 * La logica applicativa viene delegata
 * ai controller specifici.
 */
#[tonic::async_trait]
impl GeoRuggineService for GeoRuggineController {

    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        self.handle_register(
            request
        )
        .await
    }


    async fn login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        self.handle_login(
            request
        )
        .await
    }


    async fn start_trip(
        &self,
        request: Request<StartTripRequest>,
    ) -> Result<Response<StartTripResponse>, Status> {
        self.handle_start_trip(
            request
        )
        .await
    }

    async fn get_active_trip(
        &self,
        request: Request<GetActiveTripRequest>,
    ) -> Result<Response<GetActiveTripResponse>, Status> {
        self.handle_get_active_trip(
            request
        )
        .await
    }


    async fn send_position(
        &self,
        request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {
        self.handle_send_position(
            request
        )
        .await
    }


    async fn end_trip(
        &self,
        request: Request<EndTripRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.handle_end_trip(
            request
        )
        .await
    }


    async fn get_my_stats(
        &self,
        request: Request<StatsRequest>,
    ) -> Result<Response<StatsResponse>, Status> {
        self.handle_get_my_stats(
            request
        )
        .await
    }


    /*
     * Elenco conducenti registrati, accessibile
     * esclusivamente agli utenti ADMIN autenticati.
     */
    async fn get_drivers(
        &self,
        request: Request<GetDriversRequest>,
    ) -> Result<Response<GetDriversResponse>, Status> {
        self.require_admin(&request)?;

        let drivers = self.user_repository
            .get_drivers()
            .await
            .map_err(|error| {
                eprintln!("Errore recupero conducenti: {}", error);
                Status::internal("Impossibile recuperare i conducenti")
            })?;

        let drivers = drivers
            .into_iter()
            .map(|driver| DriverInfo {
                user_id: driver.id.to_string(),
                username: driver.username,
            })
            .collect();

        Ok(Response::new(GetDriversResponse {
            success: true,
            message: "Elenco conducenti recuperato".to_string(),
            drivers,
        }))
    }


    async fn get_user_stats(
        &self,
        request: Request<UserStatsRequest>,
    ) -> Result<Response<StatsResponse>, Status> {
        self.handle_get_user_stats(
            request
        )
        .await
    }


    async fn send_message_to_server(
        &self,
        request: Request<SendMessageToServerRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.handle_send_message_to_server(
            request
        )
        .await
    }


    async fn get_my_messages(
        &self,
        request: Request<GetMyMessagesRequest>,
    ) -> Result<Response<MessagesResponse>, Status> {
        self.handle_get_my_messages(
            request
        )
        .await
    }

    /*
    * Recupera lo storico dei messaggi
    * inviati dagli utenti al server.
    *
    * Operazione riservata agli ADMIN.
    */
    async fn get_messages_to_server(
        &self,
        request: Request<GetMessagesToServerRequest>,
    ) -> Result<Response<MessagesResponse>, Status> {
        self.handle_get_messages_to_server(request).await
    }


    /* 
     * type SubscribeMessagesStream = MessageStream; indica a Tonic quale tipo di stream restituisce questa RPC.
     * subscribe_messages() collega la chiamata gRPC al metodo handle_subscribe_messages() in message_controller.rs
     */
    type SubscribeMessagesStream = MessageStream;

    async fn subscribe_messages(
        &self,
        request: Request<SubscribeMessagesRequest>,
    ) -> Result<Response<Self::SubscribeMessagesStream>, Status> {
        self.handle_subscribe_messages(request).await
    }


    async fn send_direct_message(
        &self,
        request: Request<SendDirectMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.handle_send_direct_message(
            request
        )
        .await
    }


    async fn send_broadcast_message(
        &self,
        request: Request<SendBroadcastMessageRequest>,
    ) -> Result<Response<Ack>, Status> {
        self.handle_send_broadcast_message(
            request
        )
        .await
    }
}