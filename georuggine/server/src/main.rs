use server::{auth, db, state};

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
    /*
     * Stato runtime degli utenti connessi.
     * Contiene informazioni come:
     * - stato MOVING / STOPPED / DISCONNECTED;
     * - ultima posizione ricevuta;
     * - trip corrente.
     *
     * Arc permette di condividere lo stesso stato tra più task.
     * Mutex garantisce accesso sicuro concorrente.
     */
    state: Arc<Mutex<ServerState>>,

    /*
     * Mappa che associa:
     *
     * session_token -> user_id
     *
     * Viene popolata durante il login e permette agli RPC
     * successivi di identificare l'utente senza ricevere
     * direttamente lo user_id dal client.
     */
    sessions: Arc<Mutex<HashMap<String, i64>>>,
}

fn generate_session_token() -> String {
    /*
     * Generiamo un token sufficientemente lungo combinando
     * due valori casuali u128 rappresentati in esadecimale.
     */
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

        // Username e password sono campi obbligatori.
        if data.username.trim().is_empty() || data.password.is_empty() {
            return Ok(Response::new(RegisterResponse {
                success: false,
                message: "Username e password non possono essere vuoti".to_string(),
                user_id: 0,
            }));
        }

        // Apertura della connessione SQLite.
        let conn = db::open_connection()
            .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        /*
         * Prima di creare l'utente controlliamo che lo username
         * non sia già presente nel database.
         */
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

        /*
         * La password non viene salvata in chiaro:
         * viene prima trasformata in hash tramite Argon2.
         */
        let hash = auth::hash_password(&data.password)
            .map_err(|e| Status::internal(format!("Errore hashing password: {}", e)))?;

        // Inserimento dell'utente nel database.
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

        // Ricerca dell'utente nel database tramite username.
        let user = db::find_user_by_username(
            &conn,
            &data.username,
        )
        .map_err(|e| Status::internal(format!("Errore database: {}", e)))?;

        /*
         * Se lo username non esiste, il login fallisce
         * senza generare alcun token di sessione.
         */
        let Some((user_id, stored_hash)) = user else {
            return Ok(Response::new(LoginResponse {
                success: false,
                message: "Utente non trovato".to_string(),
                user_id: 0,
                session_token: String::new(),
            }));
        };

        /*
         * Confrontiamo la password ricevuta con l'hash salvato
         * nel database.
         */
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

        /*
         * Login corretto:
         * generiamo un nuovo token di sessione.
         */
        let session_token = generate_session_token();

        /*
         * Salviamo l'associazione session_token -> user_id.
         *
         * In questo modo le chiamate successive possono
         * identificare l'utente tramite il solo token.
         */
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

    /*
     * TRIP MANAGEMENT
     * start_trip, send_position, end_trip
     */
    async fn start_trip(
        &self,
        request: Request<StartTripRequest>,
    ) -> Result<Response<StartTripResponse>, Status> {
        let data = request.into_inner();

        /*
         * Estraiamo lo user_id dalla sessione.
         * Se il token non è valido, la richiesta viene rifiutata.
         */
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

        /*
         * Controlliamo che l'utente non abbia già un trip attivo.
         * Un utente non può iniziare un secondo viaggio
         * prima di aver terminato quello corrente.
         */
        {
            let mut state = self.state.lock().await;

            let user = state.get_or_create_user(user_id);

            if user.current_trip_id.is_some() {
                return Ok(Response::new(StartTripResponse {
                    success: false,
                    message: "Esiste un trip attivo per questo utente".to_string(),
                    trip_id: 0,
                }));
            }
        }

        /*
         * Apertura della connessione al database e creazione
         * persistente del nuovo trip.
         */
        let conn = db::open_connection()
            .map_err(|err| {
                Status::internal(format!(
                    "Errore nell'apertura del db: {}",
                    err
                ))
            })?;

        let trip_id = db::create_trip(&conn, user_id)
            .map_err(|err| {
                Status::internal(format!(
                    "Errore nella creazione del trip: {}",
                    err
                ))
            })?;

        /*
         * Dopo aver creato correttamente il trip nel database,
         * salviamo il suo identificativo nello stato runtime
         * dell'utente.
         */
        {
            let mut state = self.state.lock().await;

            let user = state.get_or_create_user(user_id);

            user.current_trip_id = Some(trip_id);
        }

        println!(
            "Trip {} creato per l'utente {}",
            trip_id,
            user_id
        );

        Ok(Response::new(StartTripResponse {
            success: true,
            message: "Trip iniziato correttamente".to_string(),
            trip_id,
        }))
    }

    async fn send_position(
        &self,
        request: Request<PositionUpdate>,
    ) -> Result<Response<Ack>, Status> {
        let data = request.into_inner();

        /*
         * Convertiamo latitude e longitude ricevute tramite gRPC
         * nella struttura Coordinate utilizzata dalla macchina a stati.
         */
        let coordinate = Coordinate::new(
            data.latitude,
            data.longitude,
        );

        /*
         * Identifichiamo l'utente a partire dal session_token.
         *
         * trip_id e user_id rappresentano due entità diverse:
         * lo user_id viene ottenuto dalla sessione autenticata,
         * mentre trip_id identifica il viaggio corrente.
         */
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

        // Accediamo allo stato runtime condiviso.
        let mut state = self.state.lock().await;

        /*
         * Recuperiamo lo stato dell'utente.
         * Se l'utente non era ancora presente nel ServerState,
         * viene creato automaticamente.
         */
        let user = state.get_or_create_user(user_id);

        /*
         * La posizione può essere accettata solamente se il trip_id
         * ricevuto corrisponde al trip attualmente attivo
         * per l'utente autenticato.
         *
         * Non impostiamo più current_trip_id usando il valore ricevuto
         * dal client: il trip deve essere stato creato precedentemente
         * tramite StartTrip.
         */
        match user.current_trip_id {
            Some(current_trip_id) if current_trip_id == data.trip_id => {
                /*
                 * Il trip ricevuto coincide con quello attivo:
                 * possiamo procedere con l'aggiornamento della posizione.
                 */
            }

            Some(_) => {
                /*
                 * L'utente ha un trip attivo, ma il client sta tentando
                 * di inviare una posizione per un trip differente.
                 */
                return Ok(Response::new(Ack {
                    success: false,
                    message:
                        "Trip indicato non corrisponde a quello attivo per l'utente"
                            .to_string(),
                }));
            }

            None => {
                /*
                 * L'utente non ha ancora avviato alcun trip:
                 * la posizione non deve essere accettata.
                 */
                return Ok(Response::new(Ack {
                    success: false,
                    message: "L'utente non ha un trip attivo".to_string(),
                }));
            }
        }

        /*
         * Aggiorniamo la posizione e contemporaneamente
         * verifichiamo se è avvenuta una vera transizione
         * della macchina a stati.
         *
         * Ad esempio:
         * DISCONNECTED -> MOVING
         * MOVING -> STOPPED
         * STOPPED -> MOVING
         */
        let (status, transition) =
            user.update_position_with_transition(coordinate);

        /*
         * Se lo stato è realmente cambiato, registriamo
         * per ora la transizione nel log del server.
         *
         * Successivamente questa stessa informazione verrà
         * utilizzata per inserire un record in status_event.
         */
        if let Some(transition) = transition {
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
        request: Request<EndTripRequest>,
    ) -> Result<Response<Ack>, Status> {
        let data = request.into_inner();

        /*
         * Estraiamo lo user_id dalla sessione.
         * Se il token non è valido, la richiesta viene rifiutata.
         */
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

        /*
         * Verifichiamo che il trip indicato nella richiesta
         * corrisponda al trip attualmente attivo per l'utente.
         */
        {
            let mut state = self.state.lock().await;

            let user = state.get_or_create_user(user_id);

            match user.current_trip_id {
                /*
                 * Il trip richiesto coincide con quello attivo:
                 * possiamo procedere con la chiusura.
                 */
                Some(current_trip_id) if current_trip_id == data.trip_id => {}

                /*
                 * L'utente ha un trip attivo,
                 * ma non è quello indicato nella richiesta.
                 */
                Some(_) => {
                    return Ok(Response::new(Ack {
                        success: false,
                        message:
                            "Trip indicato non corrisponde a quello attivo per l'utente"
                                .to_string(),
                    }));
                }

                /*
                 * L'utente non ha alcun trip attivo.
                 */
                None => {
                    return Ok(Response::new(Ack {
                        success: false,
                        message: "L'utente non ha un trip attivo.".to_string(),
                    }));
                }
            }
        }

        /*
         * Apertura della connessione al database e chiusura
         * persistente del trip.
         */
        let conn = db::open_connection()
            .map_err(|err| {
                Status::internal(format!(
                    "Errore nell'apertura del db: {}",
                    err
                ))
            })?;

        let trip_closed = db::end_trip(&conn, data.trip_id)
            .map_err(|err| {
                Status::internal(format!(
                    "Errore nella chiusura del trip: {}",
                    err
                ))
            })?;

        /*
         * Se il database non ha modificato alcuna riga,
         * il trip non esiste oppure era già stato chiuso.
         */
        if !trip_closed {
            return Ok(Response::new(Ack {
                success: false,
                message: "Trip non trovato nel database".to_string(),
            }));
        }

        /*
         * Il trip è stato chiuso correttamente nel database:
         * resettiamo anche il riferimento nello stato runtime.
         */
        {
            let mut state = self.state.lock().await;

            let user = state.get_or_create_user(user_id);

            user.current_trip_id = None;
        }

        Ok(Response::new(Ack {
            success: true,
            message: "Trip terminato correttamente".to_string(),
        }))
    }
}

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
        /*
         * Un token di sessione generato correttamente
         * non deve mai essere vuoto.
         */
        let token = generate_session_token();

        assert!(!token.is_empty());
    }

    #[test]
    fn generated_session_tokens_are_different() {
        /*
         * Due generazioni consecutive devono produrre
         * token differenti.
         */
        let token1 = generate_session_token();
        let token2 = generate_session_token();

        assert_ne!(token1, token2);
    }
}