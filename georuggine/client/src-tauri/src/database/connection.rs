
use std::{
    collections::HashSet,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

const TOKEN_KEY: &[u8] = b"session:token";
const USERNAME_KEY: &[u8] = b"session:username";
const ROLE_KEY: &[u8] = b"session:role";
const CLIENT_INSTANCE_ID_KEY: &[u8] = b"client:instance_id";

const MAX_CACHED_MESSAGES: usize = 200;
const MAX_CACHED_TRIP_POSITIONS: usize = 300;

// Storico viaggi DRIVER.
const MAX_HISTORY_ITEMS: usize = 30;
const MAX_CACHED_TRIP_DETAILS: usize = 30;
const MAX_HISTORY_DETAIL_POSITIONS: usize = 5000;
const MAX_TOTAL_HISTORY_POSITIONS: usize = 30000;


#[derive(Debug, Clone)]
pub struct StoredSession {
    pub token: String,
    pub username: String,
    pub role: String,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedMessage {
    pub id: String,
    pub sender_id: String,
    pub receiver_id: String,
    pub content: String,
    pub is_broadcast: bool,
    pub timestamp: i64,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTripPosition {
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedCurrentTrip {
    pub trip_id: String,
    pub status: String,
    pub last_position: Option<CachedTripPosition>,
    pub positions: Vec<CachedTripPosition>,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedDriver {
    pub user_id: String,
    pub username: String,
}


// ====================================================
// STRUTTURE DELLO STORICO
// ====================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTripHistoryItem {
    pub trip_id: String,
    pub start_time: i64,
    pub end_time: i64,
    pub duration_secs: u64,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedHistoryPosition {
    pub trip_id: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTripDetails {
    pub trip: CachedTripHistoryItem,
    pub trajectory: Vec<CachedHistoryPosition>,
}


/*
 * Ogni elemento mantiene il suo indice
 * nello storico restituito dal server.
 *
 * None = posizione non ancora sincronizzata.
 */
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CachedTripHistory {
    pub items: Vec<Option<CachedTripHistoryItem>>,
    pub total_count: u64,
}


// ====================================================
// DATABASE LOCALE
// ====================================================

#[derive(Clone)]
pub struct LocalDatabase {
    db: sled::Db,
}


impl LocalDatabase {
    pub fn open(app_data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir).map_err(|error| {
            format!(
                "Impossibile creare la cartella dati locale: {}",
                error
            )
        })?;

        let database_path = app_data_dir.join("local_db");

        let db = sled::open(database_path).map_err(|error| {
            format!(
                "Impossibile aprire il database locale: {}",
                error
            )
        })?;

        Ok(Self { db })
    }


    fn message_cache_key(username: &str) -> Vec<u8> {
        format!("messages:{}", username).into_bytes()
    }


    fn current_trip_cache_key(username: &str) -> Vec<u8> {
        format!("trip:current:{}", username).into_bytes()
    }


    fn drivers_cache_key(username: &str) -> Vec<u8> {
        format!("drivers:{}", username).into_bytes()
    }


    fn history_cache_key(username: &str) -> Vec<u8> {
        format!("trips:history:v1:{}", username).into_bytes()
    }


    fn history_details_cache_key(username: &str) -> Vec<u8> {
        format!("trips:details:v1:{}", username).into_bytes()
    }


    fn current_timestamp() -> Result<i64, String> {
        let duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| {
                format!(
                    "Impossibile determinare il timestamp corrente: {}",
                    error
                )
            })?;

        Ok(duration.as_secs() as i64)
    }


    fn flush_cache(&self, description: &str) -> Result<(), String> {
        self.db.flush().map_err(|error| {
            format!(
                "Impossibile sincronizzare {}: {}",
                description, error
            )
        })?;

        Ok(())
    }


    // ====================================================
    // IDENTIFICATIVO CLIENT
    // ====================================================

    pub fn load_or_create_client_instance_id(
        &self,
    ) -> Result<String, String> {
        if let Some(value) = self
            .db
            .get(CLIENT_INSTANCE_ID_KEY)
            .map_err(|error| {
                format!(
                    "Impossibile leggere l'identificativo locale del client: {}",
                    error
                )
            })?
        {
            let client_instance_id =
                String::from_utf8(value.to_vec()).map_err(|_| {
                    "Identificativo locale del client non valido"
                        .to_string()
                })?;

            if !client_instance_id.trim().is_empty() {
                return Ok(client_instance_id);
            }
        }

        let client_instance_id = Uuid::new_v4().to_string();

        self.db
            .insert(
                CLIENT_INSTANCE_ID_KEY,
                client_instance_id.as_bytes(),
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare l'identificativo locale del client: {}",
                    error
                )
            })?;

        self.flush_cache("l'identificativo locale del client")?;

        Ok(client_instance_id)
    }


    // ====================================================
    // SESSIONE
    // ====================================================

    pub fn save_session(
        &self,
        username: &str,
        token: &str,
        role: &str,
    ) -> Result<(), String> {
        self.db
            .insert(USERNAME_KEY, username.as_bytes())
            .map_err(|error| {
                format!(
                    "Impossibile salvare lo username locale: {}",
                    error
                )
            })?;

        self.db
            .insert(TOKEN_KEY, token.as_bytes())
            .map_err(|error| {
                format!(
                    "Impossibile salvare il token locale: {}",
                    error
                )
            })?;

        self.db
            .insert(ROLE_KEY, role.as_bytes())
            .map_err(|error| {
                format!(
                    "Impossibile salvare il ruolo locale: {}",
                    error
                )
            })?;

        self.flush_cache("la sessione locale")
    }


    pub fn load_session(
        &self,
    ) -> Result<Option<StoredSession>, String> {
        let token = self.db.get(TOKEN_KEY).map_err(|error| {
            format!(
                "Impossibile leggere il token locale: {}",
                error
            )
        })?;

        let username = self.db.get(USERNAME_KEY).map_err(|error| {
            format!(
                "Impossibile leggere lo username locale: {}",
                error
            )
        })?;

        let role = self.db.get(ROLE_KEY).map_err(|error| {
            format!(
                "Impossibile leggere il ruolo locale: {}",
                error
            )
        })?;

        let (Some(token), Some(username), Some(role)) =
            (token, username, role)
        else {
            return Ok(None);
        };

        let token = String::from_utf8(token.to_vec())
            .map_err(|_| "Token locale non valido".to_string())?;

        let username = String::from_utf8(username.to_vec())
            .map_err(|_| "Username locale non valido".to_string())?;

        let role = String::from_utf8(role.to_vec())
            .map_err(|_| "Ruolo locale non valido".to_string())?;

        if token.trim().is_empty()
            || username.trim().is_empty()
            || role.trim().is_empty()
        {
            return Ok(None);
        }

        Ok(Some(StoredSession {
            token,
            username,
            role,
        }))
    }


    pub fn clear_session(&self) -> Result<(), String> {
        self.db.remove(TOKEN_KEY).map_err(|error| {
            format!(
                "Impossibile eliminare il token locale: {}",
                error
            )
        })?;

        self.db.remove(USERNAME_KEY).map_err(|error| {
            format!(
                "Impossibile eliminare lo username locale: {}",
                error
            )
        })?;

        self.db.remove(ROLE_KEY).map_err(|error| {
            format!(
                "Impossibile eliminare il ruolo locale: {}",
                error
            )
        })?;

        self.flush_cache("la cancellazione della sessione locale")
    }


    // ====================================================
    // CACHE MESSAGGI
    // ====================================================

    pub fn load_messages(
        &self,
        username: &str,
    ) -> Result<Vec<CachedMessage>, String> {
        let key = Self::message_cache_key(username);

        let Some(value) = self.db.get(key).map_err(|error| {
            format!(
                "Impossibile leggere la cache dei messaggi: {}",
                error
            )
        })? else {
            return Ok(Vec::new());
        };

        let mut messages: Vec<CachedMessage> =
            serde_json::from_slice(value.as_ref()).map_err(|error| {
                format!(
                    "Cache locale dei messaggi non valida: {}",
                    error
                )
            })?;

        messages.sort_by(|left, right| {
            left.timestamp
                .cmp(&right.timestamp)
                .then_with(|| left.id.cmp(&right.id))
        });

        Ok(messages)
    }


    pub fn save_messages(
        &self,
        username: &str,
        messages: &[CachedMessage],
    ) -> Result<(), String> {
        let mut messages = messages.to_vec();

        let mut seen_ids = HashSet::new();

        messages.retain(|message| {
            seen_ids.insert(message.id.clone())
        });

        messages.sort_by(|left, right| {
            left.timestamp
                .cmp(&right.timestamp)
                .then_with(|| left.id.cmp(&right.id))
        });

        if messages.len() > MAX_CACHED_MESSAGES {
            let first_index =
                messages.len() - MAX_CACHED_MESSAGES;

            messages = messages.split_off(first_index);
        }

        let serialized =
            serde_json::to_vec(&messages).map_err(|error| {
                format!(
                    "Impossibile serializzare la cache dei messaggi: {}",
                    error
                )
            })?;

        self.db
            .insert(
                Self::message_cache_key(username),
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache dei messaggi: {}",
                    error
                )
            })?;

        self.flush_cache("la cache dei messaggi")
    }


    pub fn save_message(
        &self,
        username: &str,
        message: CachedMessage,
    ) -> Result<(), String> {
        let mut messages = self.load_messages(username)?;

        if let Some(existing) = messages
            .iter_mut()
            .find(|existing| existing.id == message.id)
        {
            *existing = message;
        } else {
            messages.push(message);
        }

        self.save_messages(username, &messages)
    }


    // ====================================================
    // CACHE VIAGGIO CORRENTE
    // ====================================================

    pub fn load_current_trip(
        &self,
        username: &str,
    ) -> Result<Option<CachedCurrentTrip>, String> {
        let key = Self::current_trip_cache_key(username);

        let Some(value) = self.db.get(key).map_err(|error| {
            format!(
                "Impossibile leggere la cache del viaggio corrente: {}",
                error
            )
        })? else {
            return Ok(None);
        };

        let trip: CachedCurrentTrip =
            serde_json::from_slice(value.as_ref()).map_err(|error| {
                format!(
                    "Cache locale del viaggio corrente non valida: {}",
                    error
                )
            })?;

        if trip.trip_id.trim().is_empty() {
            return Ok(None);
        }

        Ok(Some(trip))
    }


    fn persist_current_trip(
        &self,
        username: &str,
        trip: &CachedCurrentTrip,
    ) -> Result<(), String> {
        let serialized =
            serde_json::to_vec(trip).map_err(|error| {
                format!(
                    "Impossibile serializzare la cache del viaggio corrente: {}",
                    error
                )
            })?;

        self.db
            .insert(
                Self::current_trip_cache_key(username),
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache del viaggio corrente: {}",
                    error
                )
            })?;

        self.flush_cache("la cache del viaggio corrente")
    }


    pub fn save_current_trip(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
    ) -> Result<(), String> {
        let cached_trip = self.load_current_trip(username)?;

        let trip = match cached_trip {
            Some(mut trip) if trip.trip_id == trip_id => {
                trip.status = status.to_string();
                trip
            }

            _ => CachedCurrentTrip {
                trip_id: trip_id.to_string(),
                status: status.to_string(),
                last_position: None,
                positions: Vec::new(),
            },
        };

        self.persist_current_trip(username, &trip)
    }


    pub fn update_current_trip_status(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
    ) -> Result<(), String> {
        let Some(mut trip) = self.load_current_trip(username)?
        else {
            return self.save_current_trip(
                username,
                trip_id,
                status,
            );
        };

        if trip.trip_id != trip_id {
            return self.save_current_trip(
                username,
                trip_id,
                status,
            );
        }

        trip.status = status.to_string();

        self.persist_current_trip(username, &trip)
    }


    pub fn save_trip_position(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
        latitude: f64,
        longitude: f64,
    ) -> Result<(), String> {
        let timestamp = Self::current_timestamp()?;

        let position = CachedTripPosition {
            latitude,
            longitude,
            timestamp,
        };

        let cached_trip = self.load_current_trip(username)?;

        let mut trip = match cached_trip {
            Some(trip) if trip.trip_id == trip_id => trip,

            _ => CachedCurrentTrip {
                trip_id: trip_id.to_string(),
                status: status.to_string(),
                last_position: None,
                positions: Vec::new(),
            },
        };

        trip.status = status.to_string();
        trip.last_position = Some(position.clone());
        trip.positions.push(position);

        if trip.positions.len() > MAX_CACHED_TRIP_POSITIONS {
            let first_index =
                trip.positions.len() - MAX_CACHED_TRIP_POSITIONS;

            trip.positions = trip.positions.split_off(first_index);
        }

        self.persist_current_trip(username, &trip)
    }


    pub fn clear_current_trip(
        &self,
        username: &str,
    ) -> Result<(), String> {
        self.db
            .remove(Self::current_trip_cache_key(username))
            .map_err(|error| {
                format!(
                    "Impossibile eliminare la cache del viaggio corrente: {}",
                    error
                )
            })?;

        self.flush_cache(
            "la cancellazione della cache del viaggio corrente",
        )
    }


    // ====================================================
    // CACHE CONDUCENTI ADMIN
    // ====================================================

    pub fn save_drivers(
        &self,
        admin_username: &str,
        drivers: &[CachedDriver],
    ) -> Result<(), String> {
        let serialized =
            serde_json::to_vec(drivers).map_err(|error| {
                format!(
                    "Impossibile serializzare la lista conducenti: {}",
                    error
                )
            })?;

        self.db
            .insert(
                Self::drivers_cache_key(admin_username),
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache conducenti: {}",
                    error
                )
            })?;

        self.flush_cache("la cache conducenti")
    }


    pub fn load_drivers(
        &self,
        admin_username: &str,
    ) -> Result<Option<Vec<CachedDriver>>, String> {
        let key = Self::drivers_cache_key(admin_username);

        let Some(value) = self.db.get(key).map_err(|error| {
            format!(
                "Impossibile leggere la cache conducenti: {}",
                error
            )
        })? else {
            return Ok(None);
        };

        let drivers: Vec<CachedDriver> =
            serde_json::from_slice(value.as_ref()).map_err(|error| {
                format!(
                    "Cache conducenti non valida: {}",
                    error
                )
            })?;

        Ok(Some(drivers))
    }


    // ====================================================
    // CACHE STORICO VIAGGI DRIVER
    // ====================================================

    pub fn load_trip_history(
        &self,
        username: &str,
    ) -> Result<Option<CachedTripHistory>, String> {
        let key = Self::history_cache_key(username);

        let Some(value) = self.db.get(key).map_err(|error| {
            format!(
                "Impossibile leggere lo storico locale: {}",
                error
            )
        })? else {
            return Ok(None);
        };

        let history: CachedTripHistory =
            serde_json::from_slice(value.as_ref()).map_err(|error| {
                format!(
                    "Cache dello storico non valida: {}",
                    error
                )
            })?;

        Ok(Some(history))
    }


    /*
     * Memorizza una pagina dello storico.
     *
     * Una nuova prima pagina sostituisce
     * l'indice dei viaggi, non i dettagli
     * che abbiamo già salvato.
     */
    pub fn save_trip_history_page(
        &self,
        username: &str,
        offset: u64,
        trips: &[CachedTripHistoryItem],
        total_count: u64,
    ) -> Result<(), String> {
        let mut history = if offset == 0 {
            CachedTripHistory {
                items: vec![None; MAX_HISTORY_ITEMS],
                total_count,
            }
        } else {
            self.load_trip_history(username)?.unwrap_or(
                CachedTripHistory {
                    items: vec![None; MAX_HISTORY_ITEMS],
                    total_count,
                },
            )
        };

        history.total_count = total_count;
        history.items.resize(MAX_HISTORY_ITEMS, None);

        for (index, trip) in trips.iter().enumerate() {
            let Some(position) =
                offset.checked_add(index as u64)
            else {
                break;
            };

            if position >= MAX_HISTORY_ITEMS as u64 {
                break;
            }

            history.items[position as usize] =
                Some(trip.clone());
        }

        let serialized =
            serde_json::to_vec(&history).map_err(|error| {
                format!(
                    "Impossibile serializzare lo storico viaggi: {}",
                    error
                )
            })?;

        self.db
            .insert(
                Self::history_cache_key(username),
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare lo storico viaggi: {}",
                    error
                )
            })?;

        self.flush_cache("lo storico viaggi")
    }


    /*
     * Recupera una pagina soltanto se tutti
     * gli elementi richiesti sono disponibili.
     */
    pub fn load_trip_history_page(
        &self,
        username: &str,
        limit: u32,
        offset: u64,
    ) -> Result<(Vec<CachedTripHistoryItem>, u64), String> {
        let history = self
            .load_trip_history(username)?
            .ok_or_else(|| {
                "Nessuno storico viaggi salvato sul dispositivo."
                    .to_string()
            })?;

        if offset >= history.total_count {
            return Ok((Vec::new(), history.total_count));
        }

        let end = offset
            .saturating_add(u64::from(limit))
            .min(history.total_count);

        if end > MAX_HISTORY_ITEMS as u64 {
            return Err(
                "Questa pagina dello storico non è disponibile offline."
                    .to_string()
            );
        }

        let mut trips = Vec::new();

        for index in offset as usize..end as usize {
            let trip = history.items
                .get(index)
                .and_then(|item| item.as_ref())
                .ok_or_else(|| {
                    "Questa pagina non è stata ancora salvata offline."
                        .to_string()
                })?;

            trips.push(trip.clone());
        }

        Ok((trips, history.total_count))
    }


    // ====================================================
    // DETTAGLI E TRAIETTORIE DEI VIAGGI CONCLUSI
    // ====================================================

    fn load_all_trip_details(
        &self,
        username: &str,
    ) -> Result<Vec<CachedTripDetails>, String> {
        let key = Self::history_details_cache_key(username);

        let Some(value) = self.db.get(key).map_err(|error| {
            format!(
                "Impossibile leggere i dettagli dei viaggi: {}",
                error
            )
        })? else {
            return Ok(Vec::new());
        };

        serde_json::from_slice(value.as_ref()).map_err(|error| {
            format!(
                "Cache dei dettagli viaggio non valida: {}",
                error
            )
        })
    }


    /*
     * Il viaggio è disponibile offline
     * soltanto se abbiamo il suo dettaglio
     * completo in Sled.
     */
    pub fn load_trip_details(
        &self,
        username: &str,
        trip_id: &str,
    ) -> Result<Option<CachedTripDetails>, String> {
        let saved = self.load_all_trip_details(username)?;

        Ok(saved.into_iter().find(|entry| {
            entry.trip.trip_id == trip_id
        }))
    }


    /*
     * Restituisce gli UUID dei dettagli già
     * memorizzati per evitare richieste
     * gRPC inutili durante la sincronizzazione.
     */
    pub fn load_cached_trip_detail_ids(
        &self,
        username: &str,
    ) -> Result<HashSet<String>, String> {
        let details = self.load_all_trip_details(username)?;

        Ok(details
            .into_iter()
            .map(|entry| entry.trip.trip_id)
            .collect())
    }


    /*
     * Memorizza un dettaglio completo.
     *
     * La cache contiene:
     * - al massimo 30 viaggi;
     * - al massimo 5000 posizioni per viaggio;
     * - al massimo 30000 posizioni complessive.
     *
     * Non tronchiamo le traiettorie.
     */
    pub fn save_trip_details(
        &self,
        username: &str,
        details: &CachedTripDetails,
    ) -> Result<bool, String> {
        if details.trip.trip_id.trim().is_empty() {
            return Err(
                "Identificativo del viaggio non valido."
                    .to_string()
            );
        }

        if details.trajectory.len() > MAX_HISTORY_DETAIL_POSITIONS {
            return Ok(false);
        }

        let mut saved = self.load_all_trip_details(username)?;

        saved.retain(|entry| {
            entry.trip.trip_id != details.trip.trip_id
        });

        // L'elemento appena recuperato ha priorità.
        saved.insert(0, details.clone());

        while saved.len() > MAX_CACHED_TRIP_DETAILS {
            saved.pop();
        }

        /*
         * Se superiamo il limite complessivo,
         * eliminiamo i dettagli meno recenti
         * finché rientriamo nel budget.
         */
        let mut total_positions: usize = saved
            .iter()
            .map(|entry| entry.trajectory.len())
            .sum();

        while total_positions > MAX_TOTAL_HISTORY_POSITIONS
            && saved.len() > 1
        {
            if let Some(removed) = saved.pop() {
                total_positions = total_positions
                    .saturating_sub(removed.trajectory.len());
            }
        }

        let serialized =
            serde_json::to_vec(&saved).map_err(|error| {
                format!(
                    "Impossibile serializzare i dettagli viaggio: {}",
                    error
                )
            })?;

        self.db
            .insert(
                Self::history_details_cache_key(username),
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare i dettagli viaggio: {}",
                    error
                )
            })?;

        self.flush_cache("i dettagli dei viaggi")?;

        Ok(true)
    }
}
