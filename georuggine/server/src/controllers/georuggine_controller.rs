use std::sync::Arc;

use tokio::sync::Mutex;
use tonic::{Request, Response, Status};
use uuid::Uuid;

use proto::georuggine::{
    geo_ruggine_service_server::GeoRuggineService,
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

use crate::{
    services::{
        auth_service::AuthService,
        tracking_service::TrackingService,
        trip_service::TripService,
    },
    state::{
        Coordinate,
        ServerState,
    },
};


#[derive(Clone)]
pub struct GeoRuggineController {
    pub state: Arc<Mutex<ServerState>>,
    pub auth_service: Arc<AuthService>,
    pub trip_service: Arc<TripService>,
    pub tracking_service: Arc<TrackingService>,
}


impl GeoRuggineController {
    pub fn new(
        state: Arc<Mutex<ServerState>>,
        auth_service: Arc<AuthService>,
        trip_service: Arc<TripService>,
        tracking_service: Arc<TrackingService>,
    ) -> Self {
        Self {
            state,
            auth_service,
            trip_service,
            tracking_service,
        }
    }


    /*
     * Estrae il JWT dalle metadata gRPC:
     *
     * authorization: Bearer <token>
     */
    fn get_user_id_from_request<T>(
        &self,
        request: &Request<T>,
    ) -> Result<Uuid, Status> {
        let authorization = request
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

        let token = authorization
            .strip_prefix("Bearer ")
            .ok_or_else(|| {
                Status::unauthenticated(
                    "Invalid authorization format"
                )
            })?;

        self.auth_service
            .user_id_from_token(token)
            .map_err(Status::unauthenticated)
    }


    fn parse_uuid(
        value: &str,
        field_name: &str,
    ) -> Result<Uuid, Status> {
        Uuid::parse_str(value)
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


#[tonic::async_trait]
impl GeoRuggineService for GeoRuggineController {

    /*
     * REGISTER
     */
    async fn register(
        &self,
        request: Request<RegisterRequest>,
    ) -> Result<Response<RegisterResponse>, Status> {
        let data = request.into_inner();

        let result = self
            .auth_service
            .register(
                &data.username,
                &data.password,
            )
            .await;

        match result {
            Ok(user) => {
                Ok(
                    Response::new(
                        RegisterResponse {
                            success: true,
                            message:
                                "Registrazione riuscita"
                                    .to_string(),
                            user_id:
                                user.id.to_string(),
                        }
                    )
                )
            }

            Err(error) => {
                if error.contains("already in use") {
                    Err(
                        Status::already_exists(
                            error
                        )
                    )
                } else {
                    Err(
                        Status::internal(
                            error
                        )
                    )
                }
            }
        }
    }


    /*
     * LOGIN
     *
     * Restituisce il JWT.
     */
    async fn login(
        &self,
        request: Request<LoginRequest>,
    ) -> Result<Response<LoginResponse>, Status> {
        let data = request.into_inner();

        match self
            .auth_service
            .login(
                &data.username,
                &data.password,
            )
            .await
        {
            Ok(token) => {
                Ok(
                    Response::new(
                        LoginResponse {
                            token,
                        }
                    )
                )
            }

            Err(error) => {
                if error.contains("Invalid credentials") {
                    Err(
                        Status::unauthenticated(
                            error
                        )
                    )
                } else {
                    Err(
                        Status::internal(
                            error
                        )
                    )
                }
            }
        }
    }


    /*
     * START TRIP
     */
    async fn start_trip(
        &self,
        request: Request<StartTripRequest>,
    ) -> Result<Response<StartTripResponse>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        /*
         * Controlliamo prima lo stato runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            if user.current_trip_id.is_some() {
                return Ok(
                    Response::new(
                        StartTripResponse {
                            success: false,
                            message:
                                "Esiste già un trip attivo per questo utente"
                                    .to_string(),
                            trip_id:
                                String::new(),
                        }
                    )
                );
            }
        }

        /*
         * Creazione persistente su PostgreSQL.
         */
        let trip =
            self.trip_service
                .start_trip(
                    user_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nella creazione del trip: {}",
                            error
                        )
                    )
                })?;

        /*
         * Aggiornamento stato runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            user.current_trip_id =
                Some(trip.id);
        }

        println!(
            "Trip {} creato per utente {}",
            trip.id,
            user_id
        );

        Ok(
            Response::new(
                StartTripResponse {
                    success: true,
                    message:
                        "Trip iniziato correttamente"
                            .to_string(),
                    trip_id:
                        trip.id.to_string(),
                }
            )
        )
    }


    /*
     * SEND POSITION
     *
     * Qui avvengono entrambe le cose:
     *
     * 1. aggiornamento stato runtime
     * 2. persistenza su PostgreSQL
     */
    async fn send_position(
        &self,
        request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        let data =
            request.into_inner();

        let trip_id =
            Self::parse_uuid(
                &data.trip_id,
                "trip_id",
            )?;

        let coordinate =
            Coordinate::new(
                data.latitude,
                data.longitude,
            );

        /*
         * Non facciamo await verso PostgreSQL
         * mentre teniamo il Mutex di ServerState.
         *
         * Dentro questo blocco calcoliamo solamente
         * il nuovo stato e l'eventuale transizione.
         */
        let (
            status,
            transition,
        ) = {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            match user.current_trip_id {
                Some(current_trip_id)
                    if current_trip_id == trip_id =>
                {
                    // Trip corretto.
                }

                Some(_) => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,
                                message:
                                    "Trip indicato non corrisponde a quello attivo per l'utente"
                                        .to_string(),
                            }
                        )
                    );
                }

                None => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,
                                message:
                                    "L'utente non ha un trip attivo"
                                        .to_string(),
                            }
                        )
                    );
                }
            }

            user.update_position_with_transition(
                coordinate
            )
        };


        /*
         * Salviamo SEMPRE la posizione ricevuta.
         */
        self.tracking_service
            .save_position(
                trip_id,
                data.latitude,
                data.longitude,
            )
            .await
            .map_err(|error| {
                Status::internal(
                    format!(
                        "Errore nel salvataggio della posizione: {}",
                        error
                    )
                )
            })?;


        /*
         * Se c'è stato un cambio di stato,
         * salviamo anche l'evento.
         *
         * Per esempio:
         *
         * DISCONNECTED -> STOPPED
         * STOPPED      -> MOVING
         * MOVING       -> STOPPED
         */
        if let Some(transition) =
            transition
        {
            let new_status =
                format!(
                    "{:?}",
                    transition.to
                );

            self.tracking_service
                .save_status_event(
                    trip_id,
                    &new_status,
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nel salvataggio dello stato: {}",
                            error
                        )
                    )
                })?;

            println!(
                "Cambio stato user_id {}: {:?} -> {:?}",
                user_id,
                transition.from,
                transition.to
            );
        }


        println!(
            "Posizione ricevuta - user_id: {}, trip_id: {}, lat: {}, long: {}, stato: {:?}",
            user_id,
            trip_id,
            data.latitude,
            data.longitude,
            status
        );


        Ok(
            Response::new(
                Ack {
                    success: true,
                    message:
                        format!(
                            "Posizione ricevuta. Stato: {:?}",
                            status
                        ),
                }
            )
        )
    }


    /*
     * END TRIP
     */
    async fn end_trip(
        &self,
        request: Request<EndTripRequest>,
    ) -> Result<Response<Ack>, Status> {
        let user_id =
            self.get_user_id_from_request(
                &request
            )?;

        let data =
            request.into_inner();

        let trip_id =
            Self::parse_uuid(
                &data.trip_id,
                "trip_id",
            )?;


        /*
         * Verifica del trip runtime.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            match user.current_trip_id {
                Some(current_trip_id)
                    if current_trip_id == trip_id =>
                {
                    // Trip corretto.
                }

                Some(_) => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,
                                message:
                                    "Trip indicato non corrisponde a quello attivo per l'utente"
                                        .to_string(),
                            }
                        )
                    );
                }

                None => {
                    return Ok(
                        Response::new(
                            Ack {
                                success: false,
                                message:
                                    "L'utente non ha un trip attivo"
                                        .to_string(),
                            }
                        )
                    );
                }
            }
        }


        /*
         * Chiusura persistente del trip.
         */
        let closed_trip =
            self.trip_service
                .end_trip(
                    trip_id
                )
                .await
                .map_err(|error| {
                    Status::internal(
                        format!(
                            "Errore nella chiusura del trip: {}",
                            error
                        )
                    )
                })?;


        if closed_trip.is_none() {
            return Ok(
                Response::new(
                    Ack {
                        success: false,
                        message:
                            "Trip non trovato o già terminato"
                                .to_string(),
                    }
                )
            );
        }


        /*
         * Reset runtime solo dopo
         * la corretta chiusura nel DB.
         */
        {
            let mut state =
                self.state
                    .lock()
                    .await;

            let user =
                state.get_or_create_user(
                    user_id
                );

            user.current_trip_id =
                None;
        }


        println!(
            "Trip {} terminato per utente {}",
            trip_id,
            user_id
        );


        Ok(
            Response::new(
                Ack {
                    success: true,
                    message:
                        "Trip terminato correttamente"
                            .to_string(),
                }
            )
        )
    }
}