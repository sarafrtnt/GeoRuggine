use proto::georuggine::{
    EndTripRequest,
    StartTripRequest,
};

use serde::Serialize;
use tauri::{
    AppHandle,
    State,
};
use tonic::Request;

use crate::commands::tracking::spawn_tracking_task;
use crate::state::AppState;


#[derive(Debug, Serialize)]
pub struct StartTripResult {
    pub success: bool,
    pub message: String,
    pub trip_id: String,
}


#[derive(Debug, Serialize)]
pub struct EndTripResult {
    pub success: bool,
    pub message: String,
}


#[tauri::command]
pub async fn start_trip(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StartTripResult, String> {

    /*
     * Recuperiamo il JWT salvato dopo il login.
     */
    let token = {
        let client_state =
            state.client.lock().await;

        client_state
            .token
            .clone()
            .ok_or_else(|| {
                "Utente non autenticato"
                    .to_string()
            })?
    };


    /*
     * Recuperiamo la connessione gRPC.
     */
    let network = {
        let network =
            state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    /*
     * Creiamo il client autenticato.
     * L'Authorization Bearer viene inserito
     * automaticamente dall'interceptor.
     */
    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    let response =
        client
            .start_trip(
                Request::new(
                    StartTripRequest {}
                )
            )
            .await
            .map_err(|error| {
                format!(
                    "Errore durante l'avvio del viaggio: {}",
                    error.message()
                )
            })?
            .into_inner();


    /*
     * Il server può restituire il trip_id
     * anche quando il trip era già attivo.
     *
     * Se abbiamo un identificativo valido,
     * lo conserviamo nello stato locale.
     */
    if !response.trip_id.is_empty() {
        let mut client_state =
            state.client.lock().await;

        client_state.start_trip(
            response.trip_id.clone()
        );
    }


    /*
     * Se abbiamo un trip valido,
     * avviamo il tracking automatico.
     */
    if !response.trip_id.is_empty() {

        let start_position = {
            let client_state =
                state.client.lock().await;

            client_state.current_position
        };


        /*
         * Evitiamo che possano esistere
         * due task di tracking contemporaneamente.
         */
        let mut tracking_task =
            state
                .tracking_task
                .lock()
                .await;


        if let Some(task) =
            tracking_task.take()
        {
            task.abort();
        }


        let task =
            spawn_tracking_task(
                app.clone(),
                state.client.clone(),
                network.clone(),
                token.clone(),
                response.trip_id.clone(),
                start_position,
            );


        *tracking_task =
            Some(task);
    }


    Ok(
        StartTripResult {
            success:
                response.success,

            message:
                response.message,

            trip_id:
                response.trip_id,
        }
    )
}


#[tauri::command]
pub async fn end_trip(
    state: State<'_, AppState>,
) -> Result<EndTripResult, String> {

    /*
     * Recuperiamo JWT e trip corrente
     * dallo stato locale.
     */
    let (
        token,
        trip_id,
    ) = {
        let client_state =
            state.client.lock().await;


        let token =
            client_state
                .token
                .clone()
                .ok_or_else(|| {
                    "Utente non autenticato"
                        .to_string()
                })?;


        let trip_id =
            client_state
                .current_trip_id
                .clone()
                .ok_or_else(|| {
                    "Nessun viaggio attivo"
                        .to_string()
                })?;


        (
            token,
            trip_id,
        )
    };


    let network = {
        let network =
            state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| {
                "Connessione al server non disponibile"
                    .to_string()
            })?
    };


    /*
     * Fermiamo prima il task di tracking,
     * così non possono partire nuovi SendPosition
     * durante la chiusura del trip.
     */
    {
        let mut tracking_task =
            state
                .tracking_task
                .lock()
                .await;


        if let Some(task) =
            tracking_task.take()
        {
            task.abort();
        }
    }


    let mut client =
        network
            .authenticated_client(
                &token
            )?;


    let response =
        client
            .end_trip(
                Request::new(
                    EndTripRequest {
                        trip_id,
                    }
                )
            )
            .await
            .map_err(|error| {
                format!(
                    "Errore durante la chiusura del viaggio: {}",
                    error.message()
                )
            })?
            .into_inner();


    /*
     * Puliamo il trip locale soltanto
     * se il server conferma la chiusura.
     */
    if response.success {
        let mut client_state =
            state.client.lock().await;

        client_state.end_trip();
    }


    Ok(
        EndTripResult {
            success:
                response.success,

            message:
                response.message,
        }
    )
}