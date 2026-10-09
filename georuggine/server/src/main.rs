use std::{
    sync::Arc,
    time::Duration,
};

use sqlx::PgPool;
use tokio::sync::Mutex;
use tonic::transport::Server;

use proto::georuggine::
    geo_ruggine_service_server::GeoRuggineServiceServer;

use server::{
    controllers::georuggine_controller::GeoRuggineController,
    domain::state::ServerState,
    repositories::{
        message_repository::MessageRepository,
        position_repository::PositionRepository,
        status_repository::StatusRepository,
        trip_repository::TripRepository,
        user_repository::UserRepository,
    },
    services::{
        auth_service::AuthService,
        message_service::MessageService,
        stats_service::StatsService,
        tracking_service::TrackingService,
        trip_service::TripService,
    },
};


#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    /*
     * Connessione PostgreSQL.
     */
    let database_url =
        "postgresql://georuggine_user:georuggine_password@localhost:5432/georuggine_db";


    let pool =
        PgPool::connect(
            database_url
        )
        .await?;


    println!(
        "Connessione a PostgreSQL riuscita"
    );


    /*
     * ------------------------------------------------
     * REPOSITORY
     * ------------------------------------------------
     */

    let user_repository =
        UserRepository::new(
            pool.clone()
        );


    let trip_repository =
        TripRepository::new(
            pool.clone()
        );


    let position_repository =
        PositionRepository::new(
            pool.clone()
        );


    let status_repository =
        StatusRepository::new(
            pool.clone()
        );


    let message_repository =
        MessageRepository::new(
            pool.clone()
        );


    /*
     * ------------------------------------------------
     * SERVICE
     * ------------------------------------------------
     */

    let auth_service =
        Arc::new(
            AuthService::new(
                user_repository.clone()
            )
        );


    let trip_service =
        Arc::new(
            TripService::new(
                trip_repository.clone()
            )
        );


    let tracking_service =
        Arc::new(
            TrackingService::new(
                pool.clone(),
                position_repository.clone(),
                status_repository.clone(),
            )
        );


    let stats_service =
        Arc::new(
            StatsService::new(
                trip_repository,
                position_repository,
                status_repository,
            )
        );


    let message_service =
        Arc::new(
            MessageService::new(
                message_repository,
                user_repository
            )
        );


    /*
     * ------------------------------------------------
     * STATO RUNTIME SERVER
     * ------------------------------------------------
     */

    let state =
        Arc::new(
            Mutex::new(
                ServerState::new()
            )
        );


    /*
     * ------------------------------------------------
     * WATCHDOG DISCONNECTION
     * ------------------------------------------------
     */

    let state_for_watchdog =
        Arc::clone(
            &state
        );


    let tracking_service_for_watchdog =
        Arc::clone(
            &tracking_service
        );


    tokio::spawn(
        async move {

            /*
             * Controlliamo periodicamente
             * lo stato degli utenti.
             */
            let mut interval =
                tokio::time::interval(
                    Duration::from_secs(5)
                );


            loop {
                interval
                    .tick()
                    .await;


                /*
                 * Rileviamo eventuali
                 * transizioni verso DISCONNECTED.
                 */
                let transitions = {

                    let mut state =
                        state_for_watchdog
                            .lock()
                            .await;


                    state
                        .check_disconnected_users_with_transitions(
                            Duration::from_secs(40)
                        )
                };


                /*
                 * Salviamo nel DB solamente
                 * le transizioni effettivamente
                 * avvenute.
                 */
                for (
                    user_id,
                    transition,
                ) in transitions
                {
                    println!(
                        "Cambio stato user_id {}: {:?} -> {:?}",
                        user_id,
                        transition.from,
                        transition.to
                    );


                    /*
                     * Recuperiamo l'eventuale
                     * trip attivo.
                     */
                    let trip_id = {

                        let mut state =
                            state_for_watchdog
                                .lock()
                                .await;


                        let user =
                            state
                                .get_or_create_user(
                                    user_id
                                );


                        user.current_trip_id
                    };


                    /*
                     * Se esiste un trip attivo,
                     * salviamo il nuovo stato.
                     */
                    if let Some(
                        trip_id
                    ) = trip_id
                    {
                        let status =
                            transition
                                .to
                                .as_db_str();


                        if let Err(error) =
                            tracking_service_for_watchdog
                                .save_status_event(
                                    trip_id,
                                    status,
                                )
                                .await
                        {
                            eprintln!(
                                "Errore nel salvataggio dello stato {:?} per user_id {}: {}",
                                transition.to,
                                user_id,
                                error
                            );
                        }
                    }
                }
            }
        }
    );


    /*
     * ------------------------------------------------
     * CONTROLLER gRPC
     * ------------------------------------------------
     */

    let controller =
        GeoRuggineController::new(
            state,
            auth_service,
            trip_service,
            tracking_service,
            stats_service,
            message_service,
        );


    /*
     * ------------------------------------------------
     * SERVER
     * ------------------------------------------------
     */

    let address =
        "127.0.0.1:50051"
            .parse()?;


    println!(
        "Server GeoRuggine avviato su {}",
        address
    );


    Server::builder()
        .add_service(
            GeoRuggineServiceServer::new(
                controller
            )
        )
        .serve(
            address
        )
        .await?;


    Ok(())
}