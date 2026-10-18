
use proto::georuggine::GetDriversRequest;
use serde::Serialize;
use tauri::State;
use tonic::{Code, Request};

use crate::{
    database::connection::CachedDriver,
    state::AppState,
};


#[derive(Debug, Clone, Serialize)]
pub struct DriverResult {
    pub user_id: String,
    pub username: String,
}


impl From<CachedDriver> for DriverResult {
    fn from(driver: CachedDriver) -> Self {
        Self {
            user_id: driver.user_id,
            username: driver.username,
        }
    }
}


impl From<&DriverResult> for CachedDriver {
    fn from(driver: &DriverResult) -> Self {
        Self {
            user_id: driver.user_id.clone(),
            username: driver.username.clone(),
        }
    }
}


/*
 * Recupera l'elenco dei conducenti dalla cache Sled.
 *
 * Questa funzione NON contatta il server.
 */
async fn load_cached_drivers(
    state: &State<'_, AppState>,
    admin_username: &str,
) -> Result<Vec<DriverResult>, String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    let cached = database.load_drivers(admin_username)?;

    let drivers = cached.ok_or_else(|| {
        "Nessun elenco conducenti salvato sul dispositivo."
            .to_string()
    })?;

    Ok(drivers
        .into_iter()
        .map(DriverResult::from)
        .collect())
}


/*
 * Memorizza l'elenco ricevuto dal server.
 */
async fn save_cached_drivers(
    state: &State<'_, AppState>,
    admin_username: &str,
    drivers: &[DriverResult],
) -> Result<(), String> {
    let database = state.database.lock().await;

    let database = database
        .as_ref()
        .ok_or_else(|| {
            "Database locale non inizializzato".to_string()
        })?;

    let cached: Vec<CachedDriver> = drivers
        .iter()
        .map(CachedDriver::from)
        .collect();

    database.save_drivers(admin_username, &cached)
}


/*
 * GET_DRIVERS
 *
 * ONLINE:
 * - richiede l'elenco al server tramite gRPC;
 * - il server verifica l'autorizzazione ADMIN;
 * - aggiorna la cache locale in Sled.
 *
 * OFFLINE:
 * - se la RPC non è raggiungibile,
 *   restituisce la lista precedentemente salvata.
 *
 * Gli errori di autorizzazione NON vengono
 * sostituiti con dati locali.
 */
#[tauri::command]
pub async fn get_drivers(
    state: State<'_, AppState>,
) -> Result<Vec<DriverResult>, String> {
    let (token, username) = {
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
                "Username non disponibile".to_string()
            })?;

        let role = client_state
            .role
            .as_deref()
            .ok_or_else(|| {
                "Ruolo utente non disponibile".to_string()
            })?;

        if !role.eq_ignore_ascii_case("ADMIN") {
            return Err(
                "Solo gli ADMIN possono consultare i conducenti."
                    .to_string()
            );
        }

        (token, username)
    };


    /*
     * Recupera il client di rete senza mantenere
     * il mutex bloccato durante la RPC.
     */
    let network = {
        let network_guard = state.network.lock().await;
        network_guard.clone()
    };


    let Some(network) = network else {
        return load_cached_drivers(&state, &username).await;
    };


    let mut client = network.authenticated_client(&token)?;


    /*
     * Richiesta online.
     */
    let response = client
        .get_drivers(Request::new(GetDriversRequest {}))
        .await;


    match response {
        Ok(response) => {
            let response = response.into_inner();

            if !response.success {
                return Err(response.message);
            }

            let drivers: Vec<DriverResult> = response
                .drivers
                .into_iter()
                .map(|driver| DriverResult {
                    user_id: driver.user_id,
                    username: driver.username,
                })
                .collect();

            /*
             * Persistiamo i dati prima di restituirli
             * all'interfaccia React.
             *
             * Se il salvataggio locale fallisce,
             * i dati ottenuti dal server rimangono
             * comunque utilizzabili online.
             */
            if let Err(error) = save_cached_drivers(
                &state,
                &username,
                &drivers,
            )
            .await
            {
                log::error!(
                    "Errore salvataggio cache conducenti: {}",
                    error
                );
            }

            Ok(drivers)
        }

        Err(status)
            if matches!(
                status.code(),
                Code::Unavailable | Code::DeadlineExceeded
            ) =>
        {
            /*
             * Server non raggiungibile:
             * utilizziamo l'ultima lista salvata.
             */
            load_cached_drivers(&state, &username).await
        }

        Err(status) => {
            /*
             * Errori diversi dalla disconnessione,
             * inclusi UNAUTHENTICATED e
             * PERMISSION_DENIED, vengono propagati.
             */
            Err(format!(
                "Errore nel recupero dei conducenti: {}",
                status.message()
            ))
        }
    }
}
