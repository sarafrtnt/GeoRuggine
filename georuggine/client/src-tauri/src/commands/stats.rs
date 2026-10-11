use proto::georuggine::{
    StatsRequest,
    StatsResponse,
    UserStatsRequest,
};

use serde::Serialize;
use tauri::State;
use tonic::Request;

use crate::state::AppState;



// STRUTTURE RESTITUITE AL FRONTEND

// Rappresenta un singolo punto della traiettoria.
// I dati sono già forniti dal server tramite StatsResponse.
#[derive(Debug, Serialize)]
pub struct TrajectoryPointResult {
    pub trip_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}


// Contiene le statistiche da restituire a React.
#[derive(Debug, Serialize)]
pub struct StatsResult {
    pub success: bool,
    pub message: String,

    pub total_distance_km: f64,
    pub average_speed_kmh: f64,

    pub movement_duration_secs: u64,
    pub pause_duration_secs: u64,

    pub trajectory: Vec<TrajectoryPointResult>,
}



// FUNZIONI DI SUPPORTO

// Converte la risposta protobuf del server
// in una struttura serializzabile verso React.
fn convert_stats_response(
    response: StatsResponse,
) -> StatsResult {
    StatsResult {
        success: response.success,
        message: response.message,

        total_distance_km:
            response.total_distance_km,

        average_speed_kmh:
            response.average_speed_kmh,

        movement_duration_secs:
            response.movement_duration_secs,

        pause_duration_secs:
            response.pause_duration_secs,

        trajectory: response
            .trajectory
            .into_iter()
            .map(|point| TrajectoryPointResult {
                trip_id: point.trip_id,
                latitude: point.latitude,
                longitude: point.longitude,
                timestamp: point.timestamp,
            })
            .collect(),
    }
}


// Converte il periodo ricevuto da React nel valore
// numerico previsto dall'enum StatsRange del .proto:
// DAY = 1
// WEEK = 2
// MONTH = 3
fn parse_stats_range(
    range: &str,
) -> Result<i32, String> {
    match range.to_uppercase().as_str() {
        "DAY" => Ok(1),
        "WEEK" => Ok(2),
        "MONTH" => Ok(3),

        _ => Err(
            "Periodo non valido: usare DAY, WEEK o MONTH"
                .to_string()
        ),
    }
}



// GET MY STATS

// Recupera le statistiche dell'utente autenticato.
// L'identità dell'utente viene ricavata dal JWT direttamente dal server.
#[tauri::command]
pub async fn get_my_stats(
    range: String,
    state: State<'_, AppState>,
) -> Result<StatsResult, String> {

    
    let token = {
        let client_state =
            state.client.lock().await;

        client_state
            .token
            .clone()
            .ok_or_else(|| {
                "Utente non autenticato".to_string()
            })?
    };

    // Recupero del NetworkClient condiviso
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

    // client gRPC autenticato
    let mut client =
        network.authenticated_client(&token)?;

    
    let stats_range =
        parse_stats_range(&range)?;


    let response = client
        .get_my_stats(
            Request::new(
                StatsRequest {
                    range: stats_range,
                }
            )
        )
        .await
        .map_err(|error| {
            format!(
                "Errore nel recupero delle statistiche: {}",
                error.message()
            )
        })?
        .into_inner();

    Ok(convert_stats_response(response))
}



// GET USER STATS (ADMIN)

// Recupera le statistiche di un utente specifico
//RPC riservata agli ADMIN -> controllo dei permessi è effettuato dal server.
#[tauri::command]
pub async fn get_user_stats(
    user_id: String,
    range: String,
    state: State<'_, AppState>,
) -> Result<StatsResult, String> {

    
    let token = {
        let client_state =
            state.client.lock().await;

        client_state
            .token
            .clone()
            .ok_or_else(|| {
                "Utente non autenticato".to_string()
            })?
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
        network.authenticated_client(&token)?;

    
    let stats_range =
        parse_stats_range(&range)?;

    // Richiesta delle statistiche dello user_id
    let response = client
        .get_user_stats(
            Request::new(
                UserStatsRequest {
                    user_id,
                    range: stats_range,
                }
            )
        )
        .await
        .map_err(|error| {
            format!(
                "Errore nel recupero delle statistiche utente: {}",
                error.message()
            )
        })?
        .into_inner();

    Ok(convert_stats_response(response))
}
