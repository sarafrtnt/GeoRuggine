use std::{sync::Arc, time::Duration};

use sqlx::PgPool;
use tokio::sync::{Mutex, broadcast};
use tonic::transport::Server;

use proto::georuggine::{
    StatsChangeKind, StatsChangedEvent, geo_ruggine_service_server::GeoRuggineServiceServer,
};

use server::{
    controllers::georuggine_controller::GeoRuggineController,
    domain::state::ServerState,
    monitoring::cpu_logger::monitor_cpu_time,
    repositories::{
        message_repository::MessageRepository, position_repository::PositionRepository,
        status_repository::StatusRepository, trip_repository::TripRepository,
        user_repository::UserRepository,
    },
    services::{
        auth_service::AuthService, message_service::MessageService, stats_service::StatsService,
        tracking_service::TrackingService, trip_service::TripService,
    },
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    /*
     * Carica le variabili d'ambiente dal file .env,
     * se presente.
     *
     * Le variabili già definite nell'ambiente
     * hanno la precedenza.
     */
    dotenvy::dotenv().ok();

    /*
     * MONITORAGGIO TEMPO CPU
     *
     * Registra il tempo CPU utilizzato dal server
     * ogni 120 secondi.
     */
    tokio::spawn(async {
        monitor_cpu_time().await;
    });

    /*
     * ------------------------------------------------
     * CONNESSIONE POSTGRESQL
     * ------------------------------------------------
     */

    let database_url =
        std::env::var("DATABASE_URL").expect("Variabile DATABASE_URL non configurata");

    let pool = PgPool::connect(&database_url).await?;

    println!("Connessione a PostgreSQL riuscita");

    /*
     * ------------------------------------------------
     * REPOSITORY
     * ------------------------------------------------
     */

    let user_repository = UserRepository::new(pool.clone());

    let trip_repository = TripRepository::new(pool.clone());

    let position_repository = PositionRepository::new(pool.clone());

    let status_repository = StatusRepository::new(pool.clone());

    let message_repository = MessageRepository::new(pool.clone());

    /*
     * ------------------------------------------------
     * SERVICE
     * ------------------------------------------------
     */

    let jwt_secret = std::env::var("JWT_SECRET").expect("Variabile JWT_SECRET non configurata");

    let auth_service = Arc::new(AuthService::new(user_repository.clone(), jwt_secret));

    let trip_service = Arc::new(TripService::new(trip_repository.clone()));

    let tracking_service = Arc::new(TrackingService::new(
        pool.clone(),
        position_repository.clone(),
        status_repository.clone(),
    ));

    let stats_service = Arc::new(StatsService::new(
        trip_repository,
        position_repository,
        status_repository,
    ));

    let message_service = Arc::new(MessageService::new(
        message_repository,
        user_repository.clone(),
    ));

    /*
     * ------------------------------------------------
     * STATO RUNTIME SERVER
     * ------------------------------------------------
     */

    let state = Arc::new(Mutex::new(ServerState::new()));

    /*
     * ------------------------------------------------
     * STREAMING STATISTICHE
     * ------------------------------------------------
     *
     * Canale broadcast indipendente dalla messaggistica.
     *
     * I producer inviano notifiche soltanto dopo
     * che il database ha confermato le modifiche.
     *
     * Le notifiche non contengono statistiche:
     * il client recupererà i valori tramite
     * GetMyStats oppure GetUserStats.
     *
     * Il controller filtra gli eventi secondo
     * il JWT e i permessi dell'utente.
     */
    let (stats_events_tx, _) = broadcast::channel::<StatsChangedEvent>(256);

    /*
     * Il watchdog viene eseguito in un task Tokio
     * indipendente e utilizza un clone del sender.
     *
     * Il controller mantiene il sender originale.
     */
    let stats_events_tx_for_watchdog = stats_events_tx.clone();

    /*
     * ------------------------------------------------
     * WATCHDOG DISCONNECTION
     * ------------------------------------------------
     */

    let state_for_watchdog = Arc::clone(&state);

    let tracking_service_for_watchdog = Arc::clone(&tracking_service);

    tokio::spawn(async move {
        /*
         * Il watchdog controlla ogni 5 secondi
         * gli utenti che hanno smesso di inviare
         * posizioni.
         *
         * Il timeout di disconnessione è
         * di 60 secondi.
         */
        let mut interval = tokio::time::interval(Duration::from_secs(5));

        loop {
            interval.tick().await;

            /*
             * Individua le transizioni sotto lock,
             * associandole al trip corrente.
             */
            let transitions = {
                let mut state = state_for_watchdog.lock().await;

                state
                    .check_disconnected_users_with_transitions(Duration::from_secs(60))
                    .into_iter()
                    .map(|(user_id, transition)| {
                        let trip_id = state.get_or_create_user(user_id).current_trip_id;

                        (user_id, transition, trip_id)
                    })
                    .collect::<Vec<_>>()
            };

            /*
             * Il lock è stato rilasciato.
             *
             * Le operazioni sul database non
             * bloccano le RPC del server.
             */
            for (user_id, transition, trip_id) in transitions {
                println!(
                    "Cambio stato user_id {}: {:?} -> {:?}",
                    user_id, transition.from, transition.to
                );

                /*
                 * Persistiamo soltanto le vere
                 * transizioni di un trip attivo.
                 */
                if let Some(trip_id) = trip_id {
                    let status = transition.to.as_db_str();

                    match tracking_service_for_watchdog
                        .save_status_event(trip_id, status)
                        .await
                    {
                        Ok(_) => {
                            /*
                             * La transizione è stata salvata
                             * correttamente in PostgreSQL.
                             *
                             * Notifichiamo i client sottoscritti
                             * alle statistiche del conducente.
                             *
                             * Se non ci sono sottoscrittori,
                             * il funzionamento del watchdog
                             * non viene compromesso.
                             */
                            let _ = stats_events_tx_for_watchdog.send(StatsChangedEvent {
                                user_id: user_id.to_string(),
                                trip_id: trip_id.to_string(),
                                kind: StatsChangeKind::StatusChanged as i32,
                            });
                        }

                        Err(error) => {
                            eprintln!(
                                "Errore nel salvataggio dello stato {:?} per user_id {}: {}",
                                transition.to, user_id, error
                            );
                        }
                    }
                }
            }
        }
    });

    /*
     * ------------------------------------------------
     * CONTROLLER gRPC
     * ------------------------------------------------
     *
     * Il sender viene condiviso con il controller.
     * Ogni sottoscrittore riceve soltanto gli
     * eventi per cui è autorizzato.
     */

    let controller = GeoRuggineController::new(
        state,
        auth_service,
        user_repository,
        trip_service,
        tracking_service,
        stats_service,
        message_service,
        stats_events_tx,
    );

    /*
     * ------------------------------------------------
     * SERVER
     * ------------------------------------------------
     */

    let server_address =
        std::env::var("SERVER_ADDRESS").unwrap_or_else(|_| "0.0.0.0:50051".to_string());

    let address: std::net::SocketAddr = server_address.parse()?;

    println!("Server GeoRuggine avviato su {}", address);

    Server::builder()
        .add_service(GeoRuggineServiceServer::new(controller))
        .serve(address)
        .await?;

    Ok(())
}
