use serde::Serialize;
use tauri::{
    AppHandle,
    State,
};

use crate::{
    commands::{
        auth::get_network_client,
        message::spawn_message_task,
    },
    state::{
        AppState,
        Coordinate,
    },
};


#[derive(Debug, Serialize)]
pub struct ClientStateResult {
    pub current_trip_id: Option<String>,
    pub status: String,
    pub current_position: Coordinate,
}


#[tauri::command]
pub async fn get_client_state(
    state: State<'_, AppState>,
) -> Result<ClientStateResult, String> {

    let client_state =
        state.client.lock().await;


    Ok(ClientStateResult {
        current_trip_id:
            client_state
                .current_trip_id
                .clone(),

        status:
            client_state
                .status
                .clone(),

        current_position:
            client_state
                .current_position,
    })
}


#[derive(Debug, Serialize)]
pub struct SessionResult {
    pub authenticated: bool,
    pub username: Option<String>,
    pub role: Option<String>,
}


#[tauri::command]
pub async fn get_session(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<SessionResult, String> {

    let needs_restore = {
        let client_state =
            state.client.lock().await;

        !client_state.is_authenticated()
    };


    if needs_restore {
        let stored_session = {
            let database =
                state.database.lock().await;

            let database =
                database
                    .as_ref()
                    .ok_or_else(|| {
                        "Database locale non inizializzato"
                            .to_string()
                    })?;

            database.load_session()?
        };


        if let Some(stored_session) =
            stored_session
        {
            let role =
                stored_session
                    .role
                    .to_uppercase();


            if role != "DRIVER"
                && role != "ADMIN"
            {
                return Err(
                    "Ruolo salvato localmente non valido"
                        .to_string()
                );
            }


            let mut client_state =
                state.client.lock().await;


            client_state.set_session(
                stored_session.username,
                stored_session.token,
                role,
            );
        }
    }


    let (
        authenticated,
        username,
        role,
        token,
    ) = {
        let client_state =
            state.client.lock().await;


        (
            client_state.is_authenticated(),
            client_state.username.clone(),
            client_state.role.clone(),
            client_state.token.clone(),
        )
    };


    if authenticated {
        let token =
            token.ok_or_else(|| {
                "Token della sessione locale mancante"
                    .to_string()
            })?;


        let role_value =
            role
                .clone()
                .ok_or_else(|| {
                    "Ruolo della sessione locale mancante"
                        .to_string()
                })?;


        let network =
            get_network_client(
                &state
            )
            .await?;


        let mut message_task =
            state.message_task.lock().await;


        let should_start =
            message_task
                .as_ref()
                .map(|task| {
                    task.is_finished()
                })
                .unwrap_or(true);


        if should_start {

            if let Some(task) =
                message_task.take()
            {
                task.abort();
            }


            let task =
                spawn_message_task(
                    app.clone(),
                    network,
                    token,
                    role_value,
                );


            *message_task =
                Some(task);
        }
    }


    Ok(
        SessionResult {
            authenticated,
            username,
            role,
        }
    )
}