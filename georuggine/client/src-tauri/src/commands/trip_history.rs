
use std::{
    collections::HashSet,
    sync::{Arc, OnceLock},
};

use proto::georuggine::{
    GetMyTripDetailsRequest,
    GetMyTripHistoryRequest,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::Mutex;
use tonic::{Code, Request};

use crate::{
    database::connection::{
        CachedHistoryPosition,
        CachedTripDetails,
        CachedTripHistoryItem,
    },
    state::AppState,
};

const HISTORY_LIMIT: u32 = 30;

// Impedisce di eseguire due sincronizzazioni
// automatiche contemporaneamente.
static SYNC_LOCK: OnceLock<Arc<Mutex<()>>> =
    OnceLock::new();


// ====================================================
// STRUTTURE RESTITUITE AL FRONTEND
// ====================================================

#[derive(Debug, Clone, Serialize)]
pub struct TripHistoryItemResult {
    pub trip_id: String,
    pub start_time: i64,
    pub end_time: i64,
    pub duration_secs: u64,
}


#[derive(Debug, Serialize)]
pub struct TripHistoryResult {
    pub trips: Vec<TripHistoryItemResult>,
    pub total_count: u64,
    pub from_cache: bool,
}


#[derive(Debug, Clone, Serialize)]
pub struct TripPositionResult {
    pub trip_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}


#[derive(Debug, Serialize)]
pub struct TripDetailsResult {
    pub trip: TripHistoryItemResult,
    pub trajectory: Vec<TripPositionResult>,
    pub from_cache: bool,
}


// Stato della sincronizzazione automatica.
// Viene inviato a React tramite un evento Tauri.
#[derive(Debug, Clone, Serialize)]
pub struct TripHistorySyncProgress {
    pub username: String,
    pub completed: usize,
    pub total: usize,
    pub failed: usize,
    pub running: bool,
}


// ====================================================
// CONVERSIONI
// ====================================================

impl From<CachedTripHistoryItem> for TripHistoryItemResult {
    fn from(item: CachedTripHistoryItem) -> Self {
        Self {
            trip_id: item.trip_id,
            start_time: item.start_time,
            end_time: item.end_time,
            duration_secs: item.duration_secs,
        }
    }
}


impl From<CachedHistoryPosition> for TripPositionResult {
    fn from(position: CachedHistoryPosition) -> Self {
        Self {
            trip_id: position.trip_id,
            latitude: position.latitude,
            longitude: position.longitude,
            timestamp: position.timestamp,
        }
    }
}


impl From<CachedTripDetails> for TripDetailsResult {
    fn from(details: CachedTripDetails) -> Self {
        Self {
            trip: details.trip.into(),

            trajectory: details
                .trajectory
                .into_iter()
                .map(TripPositionResult::from)
                .collect(),

            from_cache: true,
        }
    }
}


// ====================================================
// AUTENTICAZIONE
// ====================================================

async fn get_driver_session(
    state: &AppState,
) -> Result<(String, String), String> {
    let client_state = state.client.lock().await;

    let token = client_state
        .token
        .clone()
        .ok_or_else(|| {
            "Utente non autenticato".to_string()
        })?;

    let username = client_state
        .username
        .clone()
        .ok_or_else(|| {
            "Username utente non disponibile".to_string()
        })?;

    let role = client_state
        .role
        .as_deref()
        .ok_or_else(|| {
            "Ruolo utente non disponibile".to_string()
        })?;

    if !role.eq_ignore_ascii_case("DRIVER") {
        return Err(
            "Lo storico viaggi è riservato ai conducenti."
                .to_string()
        );
    }

    Ok((token, username))
}


/*
 * Verifica che durante la sincronizzazione
 * l'utente non abbia cambiato account.
 *
 * Controlliamo anche il token, perché uno
 * stesso account può effettuare un nuovo login.
 */
async fn is_same_session(
    state: &AppState,
    username: &str,
    token: &str,
) -> bool {
    let client = state.client.lock().await;

    client.username.as_deref() == Some(username)
        && client.token.as_deref() == Some(token)
        && client
            .role
            .as_deref()
            .is_some_and(|role| {
                role.eq_ignore_ascii_case("DRIVER")
            })
}


// ====================================================
// LETTURA CACHE
// ====================================================

async fn load_cached_history(
    state: &AppState,
    username: &str,
    limit: u32,
    offset: u64,
) -> Result<TripHistoryResult, String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    let (trips, total_count) =
        database.load_trip_history_page(
            username,
            limit,
            offset,
        )?;

    Ok(TripHistoryResult {
        trips: trips
            .into_iter()
            .map(TripHistoryItemResult::from)
            .collect(),

        total_count,
        from_cache: true,
    })
}


async fn load_cached_details(
    state: &AppState,
    username: &str,
    trip_id: &str,
) -> Result<TripDetailsResult, String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    let details = database
        .load_trip_details(username, trip_id)?
        .ok_or_else(|| {
            "Il dettaglio di questo viaggio non è disponibile offline."
                .to_string()
        })?;

    Ok(details.into())
}


// ====================================================
// SALVATAGGIO CACHE
// ====================================================

async fn save_cached_history(
    state: &AppState,
    username: &str,
    offset: u64,
    trips: &[CachedTripHistoryItem],
    total_count: u64,
) -> Result<(), String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    database.save_trip_history_page(
        username,
        offset,
        trips,
        total_count,
    )
}


async fn save_cached_details(
    state: &AppState,
    username: &str,
    details: &CachedTripDetails,
) -> Result<bool, String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    database.save_trip_details(username, details)
}


async fn get_cached_detail_ids(
    state: &AppState,
    username: &str,
) -> Result<HashSet<String>, String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    database.load_cached_trip_detail_ids(username)
}


// ====================================================
// CONVERSIONE DELLA RISPOSTA gRPC
// ====================================================

fn convert_trip_details(
    response: proto::georuggine::GetMyTripDetailsResponse,
) -> Result<CachedTripDetails, String> {
    let trip = response.trip.ok_or_else(|| {
        "Il server non ha restituito i dati del viaggio."
            .to_string()
    })?;

    let trajectory = response
        .trajectory
        .into_iter()
        .map(|point| CachedHistoryPosition {
            trip_id: point.trip_id,
            latitude: point.latitude,
            longitude: point.longitude,
            timestamp: point.timestamp,
        })
        .collect();

    Ok(CachedTripDetails {
        trip: CachedTripHistoryItem {
            trip_id: trip.trip_id,
            start_time: trip.start_time,
            end_time: trip.end_time,
            duration_secs: trip.duration_secs,
        },
        trajectory,
    })
}


// ====================================================
// PROGRESSO SINCRONIZZAZIONE
// ====================================================

fn emit_sync_progress(
    app: &AppHandle,
    progress: &TripHistorySyncProgress,
) {
    if let Err(error) =
        app.emit("trip-history-sync", progress.clone())
    {
        log::warn!(
            "Impossibile inviare progresso sincronizzazione: {}",
            error
        );
    }
}


// ====================================================
// SINCRONIZZAZIONE AUTOMATICA IN BACKGROUND
// ====================================================

/*
 * Questa funzione viene avviata DOPO aver
 * restituito l'elenco dei viaggi a React.
 *
 * Scarica automaticamente i dettagli mancanti
 * dei primi 30 viaggi, uno alla volta.
 *
 * Non blocca l'interfaccia.
 */
fn spawn_history_sync(
    app: AppHandle,
    username: String,
    token: String,
    trips: Vec<CachedTripHistoryItem>,
) {
    let sync_lock = SYNC_LOCK
        .get_or_init(|| Arc::new(Mutex::new(())))
        .clone();

    /*
     * Se esiste già una sincronizzazione,
     * evitiamo di avviarne una seconda.
     */
    let Ok(sync_guard) = sync_lock.try_lock_owned()
    else {
        return;
    };

    tauri::async_runtime::spawn(async move {
        // Il lock rimane acquisito per tutta
        // la durata della sincronizzazione.
        let _sync_guard = sync_guard;

        let state = app.state::<AppState>();

        let total = trips.len().min(HISTORY_LIMIT as usize);

        let mut progress = TripHistorySyncProgress {
            username: username.clone(),
            completed: 0,
            total,
            failed: 0,
            running: true,
        };

        emit_sync_progress(&app, &progress);

        if !is_same_session(&state, &username, &token).await {
            progress.running = false;
            emit_sync_progress(&app, &progress);
            return;
        }

        /*
         * Recuperiamo l'elenco dei dettagli
         * già memorizzati per questo DRIVER.
         */
        let mut cached_ids =
            match get_cached_detail_ids(
                &state,
                &username,
            )
            .await
            {
                Ok(ids) => ids,

                Err(error) => {
                    log::warn!(
                        "Impossibile leggere dettagli già salvati: {}",
                        error
                    );

                    progress.running = false;
                    progress.failed = total;
                    emit_sync_progress(&app, &progress);
                    return;
                }
            };

        /*
         * Prepariamo la connessione gRPC
         * autenticata utilizzata dal task.
         */
        let network = {
            let guard = state.network.lock().await;
            guard.clone()
        };

        let Some(network) = network else {
            progress.running = false;
            emit_sync_progress(&app, &progress);
            return;
        };

        let mut client =
            match network.authenticated_client(&token) {
                Ok(client) => client,

                Err(error) => {
                    log::warn!(
                        "Impossibile iniziare sincronizzazione: {}",
                        error
                    );

                    progress.running = false;
                    emit_sync_progress(&app, &progress);
                    return;
                }
            };

        /*
         * Recupero progressivo:
         * una richiesta alla volta.
         *
         * Evitiamo di scaricare nuovamente
         * i dettagli già presenti in Sled.
         */
        for trip in trips.into_iter().take(total) {
            if !is_same_session(
                &state,
                &username,
                &token,
            )
            .await
            {
                break;
            }

            if cached_ids.contains(&trip.trip_id) {
                progress.completed += 1;
                emit_sync_progress(&app, &progress);
                continue;
            }

            let response = client
                .get_my_trip_details(
                    Request::new(
                        GetMyTripDetailsRequest {
                            trip_id: trip.trip_id.clone(),
                        }
                    )
                )
                .await;

            match response {
                Ok(response) => {
                    let details =
                        match convert_trip_details(
                            response.into_inner(),
                        ) {
                            Ok(details) => details,

                            Err(error) => {
                                log::warn!(
                                    "Dettaglio viaggio non valido: {}",
                                    error
                                );

                                progress.failed += 1;
                                emit_sync_progress(
                                    &app,
                                    &progress,
                                );
                                continue;
                            }
                        };

                    /*
                     * Protezione contro il cambio
                     * di account durante la RPC.
                     */
                    if !is_same_session(
                        &state,
                        &username,
                        &token,
                    )
                    .await
                    {
                        break;
                    }

                    match save_cached_details(
                        &state,
                        &username,
                        &details,
                    )
                    .await
                    {
                        Ok(true) => {
                            cached_ids.insert(
                                details.trip.trip_id
                            );

                            progress.completed += 1;
                        }

                        Ok(false) => {
                            /*
                             * Traiettoria troppo lunga:
                             * non salviamo dati parziali.
                             */
                            progress.failed += 1;

                            log::info!(
                                "Viaggio {} non memorizzato: limite posizioni superato",
                                trip.trip_id
                            );
                        }

                        Err(error) => {
                            progress.failed += 1;

                            log::warn!(
                                "Errore cache viaggio {}: {}",
                                trip.trip_id,
                                error
                            );
                        }
                    }
                }

                Err(status) => {
                    /*
                     * Se manca la connessione oppure
                     * il token non è più valido,
                     * interrompiamo la sincronizzazione.
                     */
                    if matches!(
                        status.code(),
                        Code::Unavailable
                            | Code::DeadlineExceeded
                            | Code::Unauthenticated
                            | Code::PermissionDenied
                    ) {
                        log::info!(
                            "Sincronizzazione interrotta: {}",
                            status.message()
                        );

                        break;
                    }

                    progress.failed += 1;

                    log::warn!(
                        "Errore sincronizzazione viaggio {}: {}",
                        trip.trip_id,
                        status.message()
                    );
                }
            }

            emit_sync_progress(&app, &progress);
        }

        progress.running = false;
        emit_sync_progress(&app, &progress);
    });
}


// ====================================================
// GET MY TRIP HISTORY
// ====================================================

#[tauri::command]
pub async fn get_my_trip_history(
    app: AppHandle,
    state: State<'_, AppState>,
    limit: Option<u32>,
    offset: Option<u64>,
) -> Result<TripHistoryResult, String> {
    let (token, username) =
        get_driver_session(&state).await?;

    let limit = limit.unwrap_or(20).clamp(1, 50);
    let offset = offset.unwrap_or(0);

    let network = {
        let guard = state.network.lock().await;
        guard.clone()
    };

    /*
     * In assenza di rete utilizziamo Sled.
     */
    let Some(network) = network else {
        return load_cached_history(
            &state,
            &username,
            limit,
            offset,
        )
        .await;
    };

    let mut client =
        network.authenticated_client(&token)?;

    /*
     * Alla prima pagina recuperiamo
     * fino a 30 viaggi, per alimentare
     * automaticamente la cache.
     */
    let server_limit = if offset == 0 {
        limit.max(HISTORY_LIMIT)
    } else {
        limit
    };

    let response = client
        .get_my_trip_history(
            Request::new(GetMyTripHistoryRequest {
                limit: server_limit,
                offset,
            })
        )
        .await;

    match response {
        Ok(response) => {
            let response = response.into_inner();

            let cached_trips: Vec<CachedTripHistoryItem> =
                response
                    .trips
                    .into_iter()
                    .map(|trip| CachedTripHistoryItem {
                        trip_id: trip.trip_id,
                        start_time: trip.start_time,
                        end_time: trip.end_time,
                        duration_secs: trip.duration_secs,
                    })
                    .collect();

            if !is_same_session(
                &state,
                &username,
                &token,
            )
            .await
            {
                return Err(
                    "Sessione cambiata durante il recupero dello storico."
                        .to_string()
                );
            }

            if let Err(error) = save_cached_history(
                &state,
                &username,
                offset,
                &cached_trips,
                response.total_count,
            )
            .await
            {
                log::warn!(
                    "Impossibile salvare lo storico: {}",
                    error
                );
            }

            /*
             * Avviamo la sincronizzazione automatica
             * soltanto dopo il recupero della
             * prima pagina.
             *
             * Il task lavora in background.
             */
            if offset == 0 {
                spawn_history_sync(
                    app,
                    username,
                    token,
                    cached_trips.clone(),
                );
            }

            let trips = cached_trips
                .into_iter()
                .take(limit as usize)
                .map(TripHistoryItemResult::from)
                .collect();

            Ok(TripHistoryResult {
                trips,
                total_count: response.total_count,
                from_cache: false,
            })
        }

        Err(status)
            if matches!(
                status.code(),
                Code::Unavailable | Code::DeadlineExceeded
            ) =>
        {
            load_cached_history(
                &state,
                &username,
                limit,
                offset,
            )
            .await
        }

        Err(status) => Err(format!(
            "Errore nel recupero dello storico viaggi: {}",
            status.message()
        )),
    }
}


// ====================================================
// GET MY TRIP DETAILS
// ====================================================

#[tauri::command]
pub async fn get_my_trip_details(
    state: State<'_, AppState>,
    trip_id: String,
) -> Result<TripDetailsResult, String> {
    let (token, username) =
        get_driver_session(&state).await?;

    let trip_id = trip_id.trim();

    if trip_id.is_empty() {
        return Err(
            "Identificativo del viaggio mancante."
                .to_string()
        );
    }

    let network = {
        let guard = state.network.lock().await;
        guard.clone()
    };

    let Some(network) = network else {
        return load_cached_details(
            &state,
            &username,
            trip_id,
        )
        .await;
    };

    let mut client =
        network.authenticated_client(&token)?;

    let response = client
        .get_my_trip_details(
            Request::new(GetMyTripDetailsRequest {
                trip_id: trip_id.to_string(),
            })
        )
        .await;

    match response {
        Ok(response) => {
            let details = convert_trip_details(
                response.into_inner(),
            )?;

            if !is_same_session(
                &state,
                &username,
                &token,
            )
            .await
            {
                return Err(
                    "Sessione cambiata durante il recupero del viaggio."
                        .to_string()
                );
            }

            match save_cached_details(
                &state,
                &username,
                &details,
            )
            .await
            {
                Ok(true) => {}

                Ok(false) => {
                    log::info!(
                        "Dettaglio non memorizzato: traiettoria oltre il limite"
                    );
                }

                Err(error) => {
                    log::warn!(
                        "Impossibile salvare il dettaglio: {}",
                        error
                    );
                }
            }

            let mut result: TripDetailsResult =
                details.into();

            result.from_cache = false;

            Ok(result)
        }

        Err(status)
            if matches!(
                status.code(),
                Code::Unavailable | Code::DeadlineExceeded
            ) =>
        {
            load_cached_details(
                &state,
                &username,
                trip_id,
            )
            .await
        }

        Err(status) => Err(format!(
            "Errore nel recupero del dettaglio viaggio: {}",
            status.message()
        )),
    }
}
