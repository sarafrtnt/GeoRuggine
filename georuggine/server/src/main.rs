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
    repositories::{
        position_repository::PositionRepository,
        status_repository::StatusRepository,
        trip_repository::TripRepository,
        user_repository::UserRepository,
    },
    services::{
        auth_service::AuthService,
        tracking_service::TrackingService,
        trip_service::TripService,
    },
    state::ServerState,
};


#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /*
     * Connessione a PostgreSQL.
     */
    let database_url =
        "postgresql://georuggine_user:georuggine_password@localhost:5432/georuggine_db";

    let pool =
        PgPool::connect(database_url)
            .await?;

    println!("Connessione a PostgreSQL riuscita");


    /*
     * Repository.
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


    /*
     * Service.
     */
    let auth_service =
        Arc::new(
            AuthService::new(
                user_repository
            )
        );

    let trip_service =
        Arc::new(
            TripService::new(
                trip_repository
            )
        );

    let tracking_service =
        Arc::new(
            TrackingService::new(
                position_repository,
                status_repository,
            )
        );


    /*
     * Stato runtime condiviso.
     */
    let state =
        Arc::new(
            Mutex::new(
                ServerState::new()
            )
        );


    /*
     * Cloni usati dal watchdog.
     */
    let state_for_watchdog =
        Arc::clone(&state);

    let tracking_service_for_watchdog =
        Arc::clone(&tracking_service);


    /*
     * Watchdog asincrono.
     *
     * Ogni 5 secondi verifica se qualche utente
     * non sta più inviando aggiornamenti.
     */
    tokio::spawn(async move {
        let mut interval =
            tokio::time::interval(
                Duration::from_secs(5)
            );

        loop {
            interval.tick().await;

            /*
             * Calcoliamo le transizioni runtime.
             *
             * Il lock viene rilasciato subito dopo,
             * prima di effettuare operazioni sul DB.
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
             * Persistiamo le transizioni.
             */
            for (user_id, transition)
                in transitions
            {
                println!(
                    "Cambio stato user_id {}: {:?} -> {:?}",
                    user_id,
                    transition.from,
                    transition.to
                );


                /*
                 * Recuperiamo il trip attivo
                 * associato all'utente.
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
                 * Se l'utente ha un trip attivo,
                 * persistiamo il nuovo stato.
                 */
                if let Some(trip_id) =
                    trip_id
                {
                    let status =
                        format!(
                            "{:?}",
                            transition.to
                        );

                    if let Err(error) =
                        tracking_service_for_watchdog
                            .save_status_event(
                                trip_id,
                                &status,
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
    });


    /*
     * Controller gRPC.
     */
    let controller =
        GeoRuggineController::new(
            state,
            auth_service,
            trip_service,
            tracking_service,
        );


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
        .serve(address)
        .await?;


    Ok(())
}