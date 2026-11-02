use std::time::Duration;

use proto::georuggine::{
    StatsChangedEvent, StatsRequest, StatsResponse, SubscribeStatsRequest, UserStatsRequest,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::task::JoinHandle;
use tonic::{Code, Request};

use crate::{
    commands::state::invalidate_expired_session, network::client::NetworkClient, state::AppState,
};

// ====================================================
// STRUTTURE RESTITUITE AL FRONTEND
// ====================================================

#[derive(Debug, Serialize)]
pub struct TrajectoryPointResult {
    pub trip_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}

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

// ====================================================
// FUNZIONI DI SUPPORTO
// ====================================================

fn convert_stats_response(response: StatsResponse) -> StatsResult {
    StatsResult {
        success: response.success,
        message: response.message,

        total_distance_km: response.total_distance_km,
        average_speed_kmh: response.average_speed_kmh,

        movement_duration_secs: response.movement_duration_secs,
        pause_duration_secs: response.pause_duration_secs,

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

/*
 * DAY   = 1
 * WEEK  = 2
 * MONTH = 3
 */
fn parse_stats_range(range: &str) -> Result<i32, String> {
    match range.to_uppercase().as_str() {
        "DAY" => Ok(1),
        "WEEK" => Ok(2),
        "MONTH" => Ok(3),

        _ => Err("Periodo non valido: usare DAY, WEEK o MONTH".to_string()),
    }
}

// ====================================================
// INVALIDAZIONE DEL JWT RIFIUTATO
// ====================================================

/*
 * Richiama la procedura centralizzata
 * di invalidazione della sessione.
 *
 * La procedura controlla che il token
 * rifiutato appartenga ancora alla
 * sessione attiva.
 *
 * Questo evita di invalidare un nuovo
 * login a causa di una richiesta vecchia.
 *
 * Le cache locali non vengono eliminate.
 */
async fn invalidate_rejected_token(app: &AppHandle, token: &str) {
    let state = app.state::<AppState>();

    let database = {
        let database = state.database.lock().await;

        database.as_ref().cloned()
    };

    let Some(database) = database else {
        log::error!("Impossibile invalidare il JWT: database locale non inizializzato");
        return;
    };

    if let Err(error) = invalidate_expired_session(
        app,
        &state.client,
        &state.network,
        &state.server_connected,
        &state.tracking_task,
        &state.message_task,
        &state.stats_task,
        &state.stats_subscription_id,
        &database,
        token,
        &state.session_transition,
    )
    .await
    {
        log::error!("Errore durante l'invalidazione della sessione: {}", error);
    }
}

/*
 * Quando UNAUTHENTICATED arriva all'interno
 * del task che riceve lo stream delle
 * statistiche, l'invalidazione deve essere
 * eseguita da un task indipendente.
 *
 * Infatti invalidate_expired_session()
 * interrompe anche stats_task.
 *
 * Avviando un task separato evitiamo
 * che il task dello streaming interrompa
 * sé stesso prima di completare la
 * procedura di invalidazione.
 */
fn schedule_token_invalidation(app: AppHandle, token: String) {
    tokio::spawn(async move {
        invalidate_rejected_token(&app, &token).await;
    });
}

// ====================================================
// GET MY STATS
// ====================================================

/*
 * Recupera le statistiche personali.
 *
 * L'identità dell'utente viene ricavata
 * dal JWT direttamente dal server.
 */
#[tauri::command]
pub async fn get_my_stats(
    range: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StatsResult, String> {
    let token = {
        let client_state = state.client.lock().await;

        client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let stats_range = parse_stats_range(&range)?;

    let response = match client
        .get_my_stats(Request::new(StatsRequest { range: stats_range }))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            /*
             * Soltanto UNAUTHENTICATED determina
             * l'invalidazione della sessione.
             *
             * Un errore di rete non deve
             * provocare il logout.
             */
            if error.code() == Code::Unauthenticated {
                invalidate_rejected_token(&app, &token).await;
            }

            return Err(format!(
                "Errore nel recupero delle statistiche: {}",
                error.message()
            ));
        }
    };

    Ok(convert_stats_response(response))
}

// ====================================================
// GET USER STATS (ADMIN)
// ====================================================

/*
 * Recupera le statistiche del conducente
 * selezionato dall'ADMIN.
 *
 * Il server verifica i permessi.
 */
#[tauri::command]
pub async fn get_user_stats(
    user_id: String,
    range: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<StatsResult, String> {
    let token = {
        let client_state = state.client.lock().await;

        client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?
    };

    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    let mut client = network.authenticated_client(&token)?;

    let stats_range = parse_stats_range(&range)?;

    let response = match client
        .get_user_stats(Request::new(UserStatsRequest {
            user_id,
            range: stats_range,
        }))
        .await
    {
        Ok(response) => response.into_inner(),

        Err(error) => {
            if error.code() == Code::Unauthenticated {
                invalidate_rejected_token(&app, &token).await;
            }

            return Err(format!(
                "Errore nel recupero delle statistiche utente: {}",
                error.message()
            ));
        }
    };

    Ok(convert_stats_response(response))
}

// ====================================================
// STREAMING STATISTICHE
// ====================================================

const STATS_RETRY_INTERVAL_SECS: u64 = 5;

/*
 * Evento inviato alla dashboard React.
 *
 * kind:
 *
 * 0 = sincronizzazione iniziale / riconnessione
 * 1 = nuova posizione salvata
 * 2 = viaggio terminato
 * 3 = cambiamento di stato salvato
 *
 * subscription_id identifica lo stream
 * che ha prodotto la notifica.
 */
#[derive(Debug, Clone, Serialize)]
pub struct StatsChangedPayload {
    pub user_id: String,
    pub trip_id: String,
    pub kind: i32,
    pub subscription_id: String,
}

impl StatsChangedPayload {
    fn from_grpc(event: StatsChangedEvent, subscription_id: &str) -> Self {
        Self {
            user_id: event.user_id,
            trip_id: event.trip_id,
            kind: event.kind,
            subscription_id: subscription_id.to_string(),
        }
    }
}

/*
 * Mantiene attiva la sottoscrizione
 * SubscribeStats.
 *
 * requested_user_id:
 *
 * None:
 *   statistiche dell'utente autenticato.
 *
 * Some(uuid):
 *   statistiche del conducente richiesto
 *   dall'ADMIN.
 *
 * In caso di errore di trasporto,
 * riprova dopo cinque secondi.
 *
 * In caso di UNAUTHENTICATED,
 * richiede l'invalidazione della
 * sessione corrente.
 */
pub async fn receive_stats_events(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    requested_user_id: Option<String>,
    subscription_id: String,
) {
    loop {
        let mut client = match network.authenticated_client(&token) {
            Ok(client) => client,

            Err(error) => {
                log::error!("Errore creazione client statistiche: {}", error);
                return;
            }
        };

        let request = SubscribeStatsRequest {
            user_id: requested_user_id.clone().unwrap_or_default(),
        };

        let response = client.subscribe_stats(Request::new(request)).await;

        let mut stream = match response {
            Ok(response) => response.into_inner(),

            Err(error) => {
                log::warn!("Errore sottoscrizione statistiche: {}", error);

                if error.code() == Code::Unauthenticated {
                    /*
                     * L'invalidazione viene eseguita
                     * da un task indipendente.
                     */
                    schedule_token_invalidation(app.clone(), token.clone());

                    return;
                }

                if error.code() == Code::PermissionDenied {
                    log::error!("Permessi insufficienti per sottoscrivere le statistiche");

                    return;
                }

                /*
                 * Gli errori di rete non invalidano
                 * la sessione e consentono il retry.
                 */
                tokio::time::sleep(Duration::from_secs(STATS_RETRY_INTERVAL_SECS)).await;

                continue;
            }
        };

        log::info!(
            "Streaming statistiche attivato: subscription_id={}",
            subscription_id
        );

        /*
         * Le notifiche broadcast non sono
         * persistite sul server.
         *
         * Dopo ogni nuova sottoscrizione,
         * chiediamo alla dashboard di
         * recuperare le statistiche correnti.
         */
        let initial_event = StatsChangedPayload {
            user_id: requested_user_id.clone().unwrap_or_default(),

            trip_id: String::new(),

            kind: 0,

            subscription_id: subscription_id.clone(),
        };

        if let Err(error) = app.emit("stats-changed", initial_event) {
            log::error!("Errore emissione sincronizzazione statistiche: {}", error);
        }

        /*
         * Ricezione delle notifiche gRPC.
         */
        loop {
            match stream.message().await {
                Ok(Some(event)) => {
                    let payload = StatsChangedPayload::from_grpc(event, &subscription_id);

                    if let Err(error) = app.emit("stats-changed", payload) {
                        log::error!("Errore emissione evento statistiche: {}", error);
                    }
                }

                Ok(None) => {
                    log::warn!("Stream statistiche terminato dal server");

                    break;
                }

                Err(error) => {
                    log::warn!("Errore ricezione stream statistiche: {}", error);

                    if error.code() == Code::Unauthenticated {
                        /*
                         * Il server ha rifiutato
                         * il JWT durante lo streaming.
                         */
                        schedule_token_invalidation(app.clone(), token.clone());

                        return;
                    }

                    /*
                     * DATA_LOSS e gli errori
                     * di trasporto causano
                     * una nuova sottoscrizione.
                     */
                    break;
                }
            }
        }

        tokio::time::sleep(Duration::from_secs(STATS_RETRY_INTERVAL_SECS)).await;
    }
}

/*
 * Avvia lo streaming in un task
 * Tokio indipendente.
 */
pub fn spawn_stats_task(
    app: AppHandle,
    network: NetworkClient,
    token: String,
    requested_user_id: Option<String>,
    subscription_id: String,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        receive_stats_events(app, network, token, requested_user_id, subscription_id).await;
    })
}

// ====================================================
// AVVIO SOTTOSCRIZIONE
// ====================================================

/*
 * Ogni sottoscrizione è identificata
 * da subscription_id.
 *
 * La gestione dei lock mantiene lo stesso
 * ordine utilizzato durante login, logout
 * e invalidazione della sessione.
 */
#[tauri::command]
pub async fn start_stats_subscription(
    app: AppHandle,
    state: State<'_, AppState>,
    user_id: Option<String>,
    subscription_id: String,
) -> Result<(), String> {
    let _session_guard = state.session_transition.lock().await;
    let subscription_id = subscription_id.trim().to_string();

    if subscription_id.is_empty() {
        return Err("Identificativo sottoscrizione mancante".to_string());
    }

    let requested_user_id = user_id
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty());

    /*
     * Recuperiamo il JWT e il ruolo corrente.
     */
    let (token, role) = {
        let client_state = state.client.lock().await;

        let token = client_state
            .token
            .clone()
            .ok_or_else(|| "Utente non autenticato".to_string())?;

        let role = client_state
            .role
            .clone()
            .ok_or_else(|| "Ruolo utente non disponibile".to_string())?;

        (token, role)
    };

    /*
     * Soltanto gli ADMIN possono indicare
     * uno user_id specifico.
     *
     * Il server esegue comunque il
     * controllo autorevole dei permessi.
     */
    if let Some(id) = &requested_user_id {
        if !role.eq_ignore_ascii_case("ADMIN") {
            return Err(
                "Solo gli ADMIN possono sottoscrivere le statistiche di altri utenti".to_string(),
            );
        }

        uuid::Uuid::parse_str(id).map_err(|_| "UUID conducente non valido".to_string())?;
    }

    /*
     * Recuperiamo la connessione condivisa.
     */
    let network = {
        let network = state.network.lock().await;

        network
            .clone()
            .ok_or_else(|| "Connessione al server non disponibile".to_string())?
    };

    /*
     * Serializziamo le operazioni
     * sulla sottoscrizione.
     *
     * Ordine dei lock:
     * 1. stats_subscription_id
     * 2. stats_task
     */
    let mut current_subscription_id = state.stats_subscription_id.lock().await;

    let mut current_task = state.stats_task.lock().await;

    /*
     * Se nel frattempo il JWT è cambiato,
     * non dobbiamo avviare uno stream
     * con credenziali obsolete.
     */
    {
        let client_state = state.client.lock().await;

        if client_state.token.as_deref() != Some(token.as_str()) {
            return Err("La sessione è cambiata durante la sottoscrizione".to_string());
        }
    }

    /*
     * Arrestiamo la sottoscrizione precedente.
     */
    if let Some(task) = current_task.take() {
        task.abort();
    }

    /*
     * Registriamo il proprietario corrente.
     */
    *current_subscription_id = Some(subscription_id.clone());

    /*
     * Avviamo lo stream autenticato.
     */
    let task = spawn_stats_task(app, network, token, requested_user_id, subscription_id);

    *current_task = Some(task);

    Ok(())
}

// ====================================================
// ARRESTO SOTTOSCRIZIONE
// ====================================================

/*
 * Interrompe lo stream soltanto
 * quando subscription_id corrisponde
 * all'identificativo attuale.
 *
 * Le richieste di stop di componenti
 * React ormai smontati non possono
 * interrompere una nuova sottoscrizione.
 */
#[tauri::command]
pub async fn stop_stats_subscription(
    state: State<'_, AppState>,
    subscription_id: String,
) -> Result<(), String> {
    let mut current_subscription_id = state.stats_subscription_id.lock().await;

    if current_subscription_id.as_deref() != Some(subscription_id.as_str()) {
        return Ok(());
    }

    let mut current_task = state.stats_task.lock().await;

    if let Some(task) = current_task.take() {
        task.abort();
    }

    *current_subscription_id = None;

    Ok(())
}
