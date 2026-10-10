use proto::georuggine::{
    EndTripRequest,
    StartTripRequest,
};

use serde::Serialize;
use tauri::State;
use tonic::Request;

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