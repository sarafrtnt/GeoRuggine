use serde::Serialize;
use tauri::State;

use crate::state::{
    AppState,
    Coordinate,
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

/*
 * Restituisce al frontend le informazioni
 * sulla sessione corrente, senza esporre il JWT
 */
#[derive(Debug, Serialize)]
pub struct SessionResult {
    pub authenticated: bool,
    pub username: Option<String>,
    pub role: Option<String>,
}

#[tauri::command]
pub async fn get_session(
    state: State<'_, AppState>,
) -> Result<SessionResult, String> {

    let client_state = state.client.lock().await;

    Ok(SessionResult {
        authenticated: client_state.is_authenticated(),
        username: client_state.username.clone(),
        role: client_state.role.clone(),
    })
}