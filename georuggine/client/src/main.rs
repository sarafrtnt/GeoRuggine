mod state;
mod randomwalker;

use std::io::{self, Write};

use crate::state::{ClientState, Coordinate};
use crate::randomwalker::{RandomWalker, RandomWalkerConfig};

use proto::georuggine::{
    geo_ruggine_service_client::GeoRuggineServiceClient,
    LoginRequest,
    RegisterRequest,
    StartTripRequest,
    EndTripRequest,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {

    let mut client =
        GeoRuggineServiceClient::connect("http://127.0.0.1:50051").await?;

    println!("Connesso al server");

    // Posizione iniziale per il Client 
    // Client e RandomWalker condividono la stessa posizione iniziale (ClientState e RandomWalkerConfig)
    let start_lat = 45.0703; // Torino
    let start_long = 7.6869; // Torino
    let start_position = Coordinate::new(start_lat, start_long);

    let mut client_state = ClientState::new(start_position);

    
    // REGISTRAZIONE / LOGIN
    
    println!("\nScegli un'operazione:");
    println!("1 - Registrazione");
    println!("2 - Login");

    print!("Scelta: ");
    io::stdout().flush()?;

    let mut choice = String::new();
    io::stdin().read_line(&mut choice)?;

    let choice = choice.trim();

    // Controllo subito la scelta
    if choice != "1" && choice != "2" {
        println!("Scelta non valida");
        return Ok(());
    }

    print!("Username: ");
    io::stdout().flush()?;

    let mut username = String::new();
    io::stdin().read_line(&mut username)?;

    let username = username.trim().to_string();

    print!("Password: ");
    io::stdout().flush()?;

    let mut password = String::new();
    io::stdin().read_line(&mut password)?;

    let password = password.trim().to_string();

    match choice {

        // REGISTRAZIONE
        "1" => {
            let request = tonic::Request::new(RegisterRequest {
                username,
                password,
            });

            let response = client.register(request).await?;
            let data = response.into_inner();

            println!("\n--- REGISTER ---");
            println!("success: {}", data.success);
            println!("message: {}", data.message);
            println!("user_id: {}", data.user_id);

            return Ok(());
        }

        // LOGIN
        "2" => {
            let request = tonic::Request::new(LoginRequest {
                username: username.clone(),
                password,
            });

            let response = client.login(request).await?;
            let data = response.into_inner();

            //gestione del fallimento del login: se il login fallisce il programma non prosegue
            if !data.success {
                println!("\n--- LOGIN ---");
                println!("success: {}", data.success);
                println!("message: {}", data.message);

                return Ok(());
            }

            //salvataggio dei dati di sessione nello stato del client
            client_state.user_id = Some(data.user_id);
            client_state.username = Some(username.clone());
            client_state.session_token = Some(data.session_token.clone());

            println!("\n--- LOGIN ---");
            println!("success: {}", data.success);
            println!("message: {}", data.message);
            println!("user_id: {}", data.user_id);
            println!("session_token: {}", data.session_token);
        }

        _ => {
            println!("Scelta non valida");
        }
    }


    // RANDOM WALKER
    // RandomWalker non esiste finché non parte un trip
    let mut walker: Option<RandomWalker> = None;


    // MENU OPERATIVO
    loop {

        println!("\nScegli un'operazione:");
        println!("1 - Avvia trip");
        println!("2 - Termina trip");
        println!("3 - Esci");

        print!("Scelta: ");
        io::stdout().flush()?;

        let mut operation = String::new();
        io::stdin().read_line(&mut operation)?;

        match operation.trim() {

            // START TRIP
            "1" => {

                let started = start_trip_client(&mut client, &mut client_state).await?;

                // Creazione del RandomWalker, se e solo se il server ha effettivamente creato il trip
                if started {
                    let walker_config = RandomWalkerConfig::new(
                        42,
                        client_state.current_position,
                        0.001,
                        0.15,
                        2,
                        10,
                    );

                    walker = Some(RandomWalker::new(walker_config));

                    println!("Simulatore di movimento inizializzato");
                }
            }

            // END TRIP
            "2" => {
                let ended = end_trip_client(&mut client, &mut client_state).await?;

                if ended {
                    walker = None;

                    println!("Simulatore di movimento terminato");
                }
            }

            "3" => {
                // Prima termino il trip e poi termino il Client
                if client_state.current_trip_id.is_some() {
                    println!("Terminazione del trip attivo...");
                    
                    let ended = end_trip_client(&mut client, &mut client_state).await?;
                    if ended { 
                        walker = None;
                    } else {
                        println!(
                            "Impossibile chiudere il client: il trip è ancora attivo"
                        );
                        continue;
                    }
                }

                println!("Chiusura client.");
                break;
            }

            _ => {
                println!("Scelta non valida");
            }
        }
    }

    Ok(())
}

/* Avvia un trip
 * Permette di gestire il caso in cui l'utente non sia autenticato (se non esiste il token di sessione))
 * Restituisce
 * - true se il server ha creato il trip
 * - false altrimenti
 */
async fn start_trip_client(
    client: &mut GeoRuggineServiceClient<tonic::transport::Channel>,
    client_state: &mut ClientState,
) -> Result<bool, Box<dyn std::error::Error>> {

    let session_token = match &client_state.session_token {
        Some(token) => token.clone(),
        None => {
            println!("Impossibile iniziare il trip: utente non autenticato");
            return Ok(false);
        }
    };

    let request = tonic::Request::new(StartTripRequest {
        session_token,
    });

    let response = client.start_trip(request).await?;
    let data = response.into_inner();

    if data.success {
        client_state.start_trip(data.trip_id);

        println!("\n--- START TRIP ---");
        println!("Trip iniziato correttamente");
        println!("trip_id: {}", data.trip_id);

        Ok(true)
    } else {
        println!("Impossibile iniziare il trip: {}", data.message);

        Ok(false)
    }

    
}


/* Termina il trip attivo
 * Permette di gestire il caso in cui l'utente non sia autenticato o non abbia un trip attivo
 * Restituisce
 * - true se il server ha terminato il trip
 * - false altrimenti
 */
async fn end_trip_client(
    client: &mut GeoRuggineServiceClient<tonic::transport::Channel>,
    client_state: &mut ClientState,
) -> Result<bool, Box<dyn std::error::Error>> {

    let session_token = match &client_state.session_token {
        Some(token) => token.clone(),
        None => {
            println!("Impossibile terminare il trip: utente non autenticato");
            return Ok(false);
        }
    };

    let trip_id = match client_state.current_trip_id {
        Some(id) => id,
        None => {
            println!("Nessun trip attivo da terminare");
            return Ok(false);
        }
    };

    let request = tonic::Request::new(EndTripRequest {
        session_token,
        trip_id,
    });

    let response = client.end_trip(request).await?;
    let data = response.into_inner();

    if data.success {
        client_state.end_trip();

        println!("\n--- END TRIP ---");
        println!("Trip {} terminato correttamente", trip_id);

        Ok(true)
    } else {
        println!("Impossibile terminare il trip: {}", data.message);

        Ok(false)


    }

    
}