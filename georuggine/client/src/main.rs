mod state;
mod randomwalker;

use std::io::{self, Write};
use crate::state::{ClientState, Coordinate};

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

    //creazione dello stato client con posizione iniziale (0.0, 0.0)
    // CLAUDIA DEVE VEDERLO
    // !!!!!
    let mut client_state = ClientState::new(
        Coordinate::new(0.0, 0.0)
    );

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
        }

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

    Ok(())
}