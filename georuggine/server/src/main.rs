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
    monitoring::cpu_logger::monitor_cpu_time,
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
     * Carica le variabili d'ambiente dal file .env,
     * se presente.
     *
     * Le variabili già definite nell'ambiente
     * di esecuzione hanno la precedenza.
     */
    dotenvy::dotenv().ok();

    /*
    * MONITORAGGIO TEMPO CPU
    *
    * Avvia un task Tokio indipendente che registra
    * il tempo CPU utilizzato dal server ogni 120 secondi.
    */
    tokio::spawn(async {
        monitor_cpu_time().await;
    });

    /*
     * Connessione PostgreSQL.
     *  Recupera l'URL di connessione a PostgreSQL
     * dalle variabili d'ambiente caricate dal file .env.
     *
     * Se DATABASE_URL non è definita, il server
     * termina con un errore esplicito.
     */
    let database_url = std::env::var("DATABASE_URL")
    .expect("Variabile DATABASE_URL non configurata");


    let pool =
        PgPool::connect(
            &database_url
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

    /*
     * Recupera il segreto JWT dalle variabili d'ambiente.
     * Se non è configurato, il server non può avviarsi.
     */
    let jwt_secret = std::env::var("JWT_SECRET")
    .expect("Variabile JWT_SECRET non configurata");

    let auth_service =
        Arc::new(
            AuthService::new(
                user_repository.clone(),
                jwt_secret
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
                user_repository.clone()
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
             * Il watchdog controlla periodicamente
             * se gli utenti hanno smesso di inviare
             * aggiornamenti di posizione.
             *
             * Il controllo viene eseguito ogni 5 secondi,
             * mentre il timeout effettivo è di 60 secondi.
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
                 * Le posizioni sono attese ogni 30 secondi.
                 *
                 * Utilizziamo un timeout di 60 secondi
                 * per tollerare eventuali piccoli ritardi
                 * di rete o scheduling senza dichiarare
                 * erroneamente il client DISCONNECTED.
                 *
                 * Recuperiamo anche il trip_id mentre
                 * manteniamo lo stesso lock sullo stato,
                 * così transizione e trip associato
                 * appartengono allo stesso snapshot runtime.
                 */
                let transitions = {

                    let mut state =
                        state_for_watchdog
                            .lock()
                            .await;


                    let detected_transitions =
                        state
                            .check_disconnected_users_with_transitions(
                                Duration::from_secs(60)
                            );


                    detected_transitions
                        .into_iter()
                        .map(
                            |(
                                user_id,
                                transition,
                            )| {

                                let trip_id =
                                    state
                                        .get_or_create_user(
                                            user_id
                                        )
                                        .current_trip_id;


                                (
                                    user_id,
                                    transition,
                                    trip_id,
                                )
                            }
                        )
                        .collect::<Vec<_>>()
                };


                /*
                 * Il lock sullo stato runtime è già stato
                 * rilasciato.
                 *
                 * Le operazioni PostgreSQL vengono quindi
                 * eseguite senza bloccare le RPC del server.
                 */
                for (
                    user_id,
                    transition,
                    trip_id,
                ) in transitions
                {
                    println!(
                        "Cambio stato user_id {}: {:?} -> {:?}",
                        user_id,
                        transition.from,
                        transition.to
                    );


                    /*
                     * Salviamo nel database soltanto
                     * le vere transizioni appartenenti
                     * a un trip attivo.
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
            user_repository,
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

    /*
     * Recupera l'indirizzo del server gRPC
     * dalle variabili d'ambiente.
     *
     * Se SERVER_ADDRESS non è definita,
     * il server ascolta su tutte le interfacce di rete.
     */
    let server_address = std::env::var("SERVER_ADDRESS")
    .unwrap_or_else(|_| "0.0.0.0:50051".to_string());

    // Converte la stringa in un indirizzo di rete valido.
    let address: std::net::SocketAddr = server_address.parse()?;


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