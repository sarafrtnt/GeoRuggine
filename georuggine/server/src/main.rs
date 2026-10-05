use std::{
    collections::HashMap,
    sync::Arc,
    time::Duration,
};

use tokio::sync::Mutex;
use tonic::transport::Server;

use proto::georuggine::
    geo_ruggine_service_server::GeoRuggineServiceServer;

use server::{
    service::GeoRuggineServer,
    state::ServerState,
};


#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = "127.0.0.1:50051".parse()?;

    /*
     * Stato runtime condiviso tra:
     * - RPC del server;
     * - watchdog per le disconnessioni.
     */
    let state = Arc::new(
        Mutex::new(
            ServerState::new()
        )
    );

    /*
     * Mappa condivisa delle sessioni attive.
     */
    let sessions = Arc::new(
        Mutex::new(
            HashMap::new()
        )
    );

    /*
     * Arc::clone non crea una copia del ServerState.
     *
     * Crea un nuovo riferimento allo stesso oggetto condiviso,
     * che può quindi essere utilizzato dal task watchdog
     * senza sottrarre state al servizio gRPC.
     */
    let state_for_watchdog = Arc::clone(&state);

    /*
     * Task asincrono indipendente dal server gRPC.
     *
     * Il suo compito è controllare periodicamente se
     * qualche utente ha smesso di inviare posizioni.
     */
    tokio::spawn(async move {
        /*
         * Eseguiamo il controllo ogni 5 secondi.
         *
         * Questo non significa che il timeout sia 5 secondi:
         * semplicemente il watchdog verifica periodicamente
         * la situazione degli utenti.
         */
        let mut interval =
            tokio::time::interval(Duration::from_secs(5));

        loop {
            interval.tick().await;

            let mut state = state_for_watchdog.lock().await;

            /*
             * Le posizioni sono attese ogni 30 secondi.
             *
             * Utilizziamo un timeout di 40 secondi per introdurre
             * una piccola tolleranza rispetto a eventuali ritardi
             * di rete o scheduling.
             *
             * Il metodo restituisce esclusivamente le vere
             * transizioni verso DISCONNECTED.
             */
            let transitions =
                state.check_disconnected_users_with_transitions(
                    Duration::from_secs(40)
                );

            /*
             * Se un utente ha cambiato stato, per ora registriamo
             * la transizione nel log del server.
             *
             * Più avanti questi eventi saranno persistiti
             * nella tabella status_event.
             */
            for (user_id, transition) in transitions {
                println!(
                    "Cambio stato user_id {}: {:?} -> {:?}",
                    user_id,
                    transition.from,
                    transition.to
                );
            }
        }
    });

    /*
     * Il servizio gRPC riceve gli stessi Arc creati sopra:
     * quindi RPC e watchdog lavorano sullo stesso stato.
     */
    let service = GeoRuggineServer {
        state,
        sessions,
        db_path: "../data/georuggineDB.db".to_string(),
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

