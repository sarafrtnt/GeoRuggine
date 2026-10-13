use proto::georuggine::{
    LoginRequest,
    RegisterRequest,
};

use serde::Serialize;
use tauri::{AppHandle, State};
use tonic::Request;

use crate::{
    commands::message::spawn_message_task,
    network::client::NetworkClient,
    state::AppState,
};

use base64::{
    Engine as _,
    engine::general_purpose::URL_SAFE_NO_PAD,
};

use serde_json::Value;


#[derive(Debug, Serialize)]
pub struct RegisterResult {
    pub success: bool,
    pub message: String,
    pub user_id: String,
}


#[derive(Debug, Serialize)]
pub struct LoginResult {
    pub token: String,
    pub username: String,
}


pub(crate) async fn get_network_client(
    state: &State<'_, AppState>,
) -> Result<NetworkClient, String> {

    let mut network =
        state.network.lock().await;


    if let Some(client) =
        network.as_ref()
    {
        return Ok(
            client.clone()
        );
    }


    let client =
        NetworkClient::connect_default()
            .await?;


    *network =
        Some(
            client.clone()
        );


    Ok(client)
}


#[tauri::command]
pub async fn register(
    username: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<RegisterResult, String> {

    let network =
        get_network_client(
            &state
        )
        .await?;


    let mut client =
        network.public_client();


    let request =
        RegisterRequest {
            username,
            password,
        };


    let response =
        client
            .register(
                Request::new(
                    request
                )
            )
            .await
            .map_err(|error| {
                format!(
                    "Errore durante la registrazione: {}",
                    error.message()
                )
            })?
            .into_inner();


    Ok(
        RegisterResult {
            success:
                response.success,

            message:
                response.message,

            user_id:
                response.user_id,
        }
    )
}


// Funzione di supporto
// Estrae il ruolo dal payload del JWT ricevuto dal server
fn get_role_from_token(
    token: &str,
) -> Result<String, String> {

    // Un JWT ha tre parti separate da punti:
    // header.payload.signature
    let parts: Vec<&str> =
        token.split('.').collect();

    if parts.len() != 3 {
        return Err("Formato JWT non valido".to_string());
    }

    // Decodifica del payload Base64URL
    let payload = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| {
            "Impossibile decodificare il JWT".to_string()
        })?;

    // Conversione del payload JSON
    let claims: Value =
        serde_json::from_slice(&payload)
            .map_err(|_| {
                "Payload JWT non valido".to_string()
            })?;

    // Recupero del ruolo
    let role = claims
        .get("role")
        .and_then(Value::as_str)
        .ok_or_else(|| {
            "Ruolo non presente nel JWT".to_string()
        })?
        .to_uppercase();

    // Verifica del ruolo
    match role.as_str() {
        "DRIVER" | "ADMIN" => Ok(role),
        _ => Err("Ruolo utente non riconosciuto".to_string()),
    }
}


#[tauri::command]
pub async fn login(
    username: String,
    password: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<LoginResult, String> {

    let network =
        get_network_client(
            &state
        )
        .await?;


    let mut client =
        network.public_client();


    let request =
        LoginRequest {
            username:
                username.clone(),

            password,
        };


    let response =
        client
            .login(
                Request::new(
                    request
                )
            )
            .await
            .map_err(|error| {
                format!(
                    "Errore durante il login: {}",
                    error.message()
                )
            })?
            .into_inner();


    let token =
        response.token;


    if token.trim().is_empty() {
        return Err(
            "Il server ha restituito un token vuoto"
                .to_string()
        );
    }


    let role = get_role_from_token(&token)?;


    {
        let database =
            state.database.lock().await;

        let database =
            database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato"
                        .to_string()
                })?;

        database.save_session(
            &username,
            &token,
            &role,
        )?;
    }


    {
        let mut client_state =
            state.client.lock().await;


        client_state.set_session(
            username.clone(),
            token.clone(),
            role.clone(),
        );
    }


    // Interrompe l'eventuale task di messaggistica precedente
    // e avvia la ricezione per l'utente appena autenticato.
    {
        let mut message_task = state.message_task.lock().await;

        if let Some(task) = message_task.take() {
            task.abort();
        }

        let task = spawn_message_task(
            app.clone(),
            network.clone(),
            token.clone(),
            role.clone(),
        );

        *message_task = Some(task);
    }


    Ok(
        LoginResult {
            token,
            username,
        }
    )
}


#[tauri::command]
pub async fn logout(
    state: State<'_, AppState>,
) -> Result<(), String> {

    // Interrompe il tracking locale, se presente
    // Il viaggio rimane aperto sul server
    {
        let mut tracking_task =
            state.tracking_task.lock().await;

        if let Some(task) = tracking_task.take() {
            task.abort();
        }
    }


    // Interrompe la ricezione dei messaggi al logout.
    {
        let mut message_task =
            state.message_task.lock().await;

        if let Some(task) = message_task.take() {
            task.abort();
        }
    }


    // Cancella la sessione persistita localmente.
    {
        let database =
            state.database.lock().await;

        let database =
            database
                .as_ref()
                .ok_or_else(|| {
                    "Database locale non inizializzato"
                        .to_string()
                })?;

        database.clear_session()?;
    }


    // Cancella JWT, username, ruolo e viaggio locale.
    {
        let mut client_state =
            state.client.lock().await;

        client_state.clear_session();
    }


    Ok(())
}