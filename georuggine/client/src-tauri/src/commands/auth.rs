use proto::georuggine::{
    LoginRequest,
    RegisterRequest,
};

use serde::Serialize;
use tauri::State;
use tonic::Request;

use crate::{
    network::client::NetworkClient,
    state::AppState,
};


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


async fn get_network_client(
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


#[tauri::command]
pub async fn login(
    username: String,
    password: String,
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


    {
        let mut client_state =
            state.client.lock().await;


        client_state.set_session(
            username.clone(),
            token.clone(),
        );
    }


    Ok(
        LoginResult {
            token,
            username,
        }
    )
}