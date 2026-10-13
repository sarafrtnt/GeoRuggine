use std::{
    collections::HashSet,
    fs,
    path::Path,
    time::{
        SystemTime,
        UNIX_EPOCH,
    },
};

use serde::{
    Deserialize,
    Serialize,
};

use uuid::Uuid;


const TOKEN_KEY: &[u8] = b"session:token";
const USERNAME_KEY: &[u8] = b"session:username";
const ROLE_KEY: &[u8] = b"session:role";

const CLIENT_INSTANCE_ID_KEY: &[u8] =
    b"client:instance_id";

const MAX_CACHED_MESSAGES: usize = 200;
const MAX_CACHED_TRIP_POSITIONS: usize = 300;


#[derive(Debug, Clone)]
pub struct StoredSession {
    pub token: String,
    pub username: String,
    pub role: String,
}


#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
)]
pub struct CachedMessage {
    pub id: String,
    pub sender_id: String,
    pub receiver_id: String,
    pub content: String,
    pub is_broadcast: bool,
    pub timestamp: i64,
}


#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
)]
pub struct CachedTripPosition {
    pub latitude: f64,
    pub longitude: f64,
    pub timestamp: i64,
}


#[derive(
    Debug,
    Clone,
    Serialize,
    Deserialize,
)]
pub struct CachedCurrentTrip {
    pub trip_id: String,
    pub status: String,
    pub last_position:
        Option<CachedTripPosition>,
    pub positions:
        Vec<CachedTripPosition>,
}


#[derive(Clone)]
pub struct LocalDatabase {
    db: sled::Db,
}


impl LocalDatabase {

    pub fn open(
        app_data_dir: &Path,
    ) -> Result<Self, String> {

        fs::create_dir_all(
            app_data_dir
        )
        .map_err(|error| {
            format!(
                "Impossibile creare la cartella dati locale: {}",
                error
            )
        })?;


        let database_path =
            app_data_dir.join(
                "local_db"
            );


        let db =
            sled::open(
                database_path
            )
            .map_err(|error| {
                format!(
                    "Impossibile aprire il database locale: {}",
                    error
                )
            })?;


        Ok(
            Self {
                db,
            }
        )
    }


    fn message_cache_key(
        username: &str,
    ) -> Vec<u8> {
        format!(
            "messages:{}",
            username
        )
        .into_bytes()
    }


    fn current_trip_cache_key(
        username: &str,
    ) -> Vec<u8> {
        format!(
            "trip:current:{}",
            username
        )
        .into_bytes()
    }


    fn current_timestamp(
    ) -> Result<i64, String> {

        let duration =
            SystemTime::now()
                .duration_since(
                    UNIX_EPOCH
                )
                .map_err(|error| {
                    format!(
                        "Impossibile determinare il timestamp corrente: {}",
                        error
                    )
                })?;


        Ok(
            duration.as_secs() as i64
        )
    }


    pub fn load_or_create_client_instance_id(
        &self,
    ) -> Result<String, String> {

        if let Some(value) =
            self.db
                .get(
                    CLIENT_INSTANCE_ID_KEY
                )
                .map_err(|error| {
                    format!(
                        "Impossibile leggere l'identificativo locale del client: {}",
                        error
                    )
                })?
        {
            let client_instance_id =
                String::from_utf8(
                    value.to_vec()
                )
                .map_err(|_| {
                    "Identificativo locale del client non valido"
                        .to_string()
                })?;


            if !client_instance_id
                .trim()
                .is_empty()
            {
                return Ok(
                    client_instance_id
                );
            }
        }


        let client_instance_id =
            Uuid::new_v4()
                .to_string();


        self.db
            .insert(
                CLIENT_INSTANCE_ID_KEY,
                client_instance_id
                    .as_bytes(),
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare l'identificativo locale del client: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare l'identificativo locale del client: {}",
                    error
                )
            })?;


        Ok(
            client_instance_id
        )
    }


    pub fn save_session(
        &self,
        username: &str,
        token: &str,
        role: &str,
    ) -> Result<(), String> {

        self.db
            .insert(
                USERNAME_KEY,
                username.as_bytes(),
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare lo username locale: {}",
                    error
                )
            })?;


        self.db
            .insert(
                TOKEN_KEY,
                token.as_bytes(),
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare il token locale: {}",
                    error
                )
            })?;


        self.db
            .insert(
                ROLE_KEY,
                role.as_bytes(),
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare il ruolo locale: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare la sessione locale: {}",
                    error
                )
            })?;


        Ok(())
    }


    pub fn load_session(
        &self,
    ) -> Result<Option<StoredSession>, String> {

        let token =
            self.db
                .get(TOKEN_KEY)
                .map_err(|error| {
                    format!(
                        "Impossibile leggere il token locale: {}",
                        error
                    )
                })?;


        let username =
            self.db
                .get(USERNAME_KEY)
                .map_err(|error| {
                    format!(
                        "Impossibile leggere lo username locale: {}",
                        error
                    )
                })?;


        let role =
            self.db
                .get(ROLE_KEY)
                .map_err(|error| {
                    format!(
                        "Impossibile leggere il ruolo locale: {}",
                        error
                    )
                })?;


        let (
            Some(token),
            Some(username),
            Some(role),
        ) = (
            token,
            username,
            role,
        ) else {
            return Ok(None);
        };


        let token =
            String::from_utf8(
                token.to_vec()
            )
            .map_err(|_| {
                "Token locale non valido"
                    .to_string()
            })?;


        let username =
            String::from_utf8(
                username.to_vec()
            )
            .map_err(|_| {
                "Username locale non valido"
                    .to_string()
            })?;


        let role =
            String::from_utf8(
                role.to_vec()
            )
            .map_err(|_| {
                "Ruolo locale non valido"
                    .to_string()
            })?;


        if token.trim().is_empty()
            || username.trim().is_empty()
            || role.trim().is_empty()
        {
            return Ok(None);
        }


        Ok(
            Some(
                StoredSession {
                    token,
                    username,
                    role,
                }
            )
        )
    }


    pub fn clear_session(
        &self,
    ) -> Result<(), String> {

        self.db
            .remove(TOKEN_KEY)
            .map_err(|error| {
                format!(
                    "Impossibile eliminare il token locale: {}",
                    error
                )
            })?;


        self.db
            .remove(USERNAME_KEY)
            .map_err(|error| {
                format!(
                    "Impossibile eliminare lo username locale: {}",
                    error
                )
            })?;


        self.db
            .remove(ROLE_KEY)
            .map_err(|error| {
                format!(
                    "Impossibile eliminare il ruolo locale: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare la cancellazione della sessione locale: {}",
                    error
                )
            })?;


        Ok(())
    }


    pub fn load_messages(
        &self,
        username: &str,
    ) -> Result<Vec<CachedMessage>, String> {

        let key =
            Self::message_cache_key(
                username
            );


        let Some(value) =
            self.db
                .get(key)
                .map_err(|error| {
                    format!(
                        "Impossibile leggere la cache dei messaggi: {}",
                        error
                    )
                })?
        else {
            return Ok(Vec::new());
        };


        let mut messages:
            Vec<CachedMessage> =
            serde_json::from_slice(
                value.as_ref()
            )
            .map_err(|error| {
                format!(
                    "Cache locale dei messaggi non valida: {}",
                    error
                )
            })?;


        messages.sort_by(
            |left, right| {
                left.timestamp
                    .cmp(&right.timestamp)
                    .then_with(|| {
                        left.id.cmp(&right.id)
                    })
            }
        );


        Ok(messages)
    }


    pub fn save_messages(
        &self,
        username: &str,
        messages: &[CachedMessage],
    ) -> Result<(), String> {

        let mut messages =
            messages.to_vec();


        // Rimuove eventuali duplicati usando
        // l'ID persistente assegnato dal server.
        let mut seen_ids =
            HashSet::new();

        messages.retain(
            |message| {
                seen_ids.insert(
                    message.id.clone()
                )
            }
        );


        messages.sort_by(
            |left, right| {
                left.timestamp
                    .cmp(&right.timestamp)
                    .then_with(|| {
                        left.id.cmp(&right.id)
                    })
            }
        );


        // Manteniamo soltanto gli ultimi messaggi
        // per evitare una crescita illimitata
        // del database locale.
        if messages.len()
            > MAX_CACHED_MESSAGES
        {
            let first_index =
                messages.len()
                    - MAX_CACHED_MESSAGES;

            messages =
                messages
                    .split_off(
                        first_index
                    );
        }


        let serialized =
            serde_json::to_vec(
                &messages
            )
            .map_err(|error| {
                format!(
                    "Impossibile serializzare la cache dei messaggi: {}",
                    error
                )
            })?;


        let key =
            Self::message_cache_key(
                username
            );


        self.db
            .insert(
                key,
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache dei messaggi: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare la cache dei messaggi: {}",
                    error
                )
            })?;


        Ok(())
    }


    pub fn save_message(
        &self,
        username: &str,
        message: CachedMessage,
    ) -> Result<(), String> {

        let mut messages =
            self.load_messages(
                username
            )?;


        if let Some(existing) =
            messages
                .iter_mut()
                .find(
                    |existing| {
                        existing.id
                            == message.id
                    }
                )
        {
            *existing = message;
        } else {
            messages.push(message);
        }


        self.save_messages(
            username,
            &messages,
        )
    }


    pub fn load_current_trip(
        &self,
        username: &str,
    ) -> Result<Option<CachedCurrentTrip>, String> {

        let key =
            Self::current_trip_cache_key(
                username
            );


        let Some(value) =
            self.db
                .get(key)
                .map_err(|error| {
                    format!(
                        "Impossibile leggere la cache del viaggio corrente: {}",
                        error
                    )
                })?
        else {
            return Ok(None);
        };


        let trip:
            CachedCurrentTrip =
            serde_json::from_slice(
                value.as_ref()
            )
            .map_err(|error| {
                format!(
                    "Cache locale del viaggio corrente non valida: {}",
                    error
                )
            })?;


        if trip.trip_id
            .trim()
            .is_empty()
        {
            return Ok(None);
        }


        Ok(
            Some(trip)
        )
    }


    fn persist_current_trip(
        &self,
        username: &str,
        trip: &CachedCurrentTrip,
    ) -> Result<(), String> {

        let serialized =
            serde_json::to_vec(
                trip
            )
            .map_err(|error| {
                format!(
                    "Impossibile serializzare la cache del viaggio corrente: {}",
                    error
                )
            })?;


        let key =
            Self::current_trip_cache_key(
                username
            );


        self.db
            .insert(
                key,
                serialized,
            )
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache del viaggio corrente: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare la cache del viaggio corrente: {}",
                    error
                )
            })?;


        Ok(())
    }


    pub fn save_current_trip(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
    ) -> Result<(), String> {

        let cached_trip =
            self.load_current_trip(
                username
            )?;


        let trip =
            match cached_trip {

                Some(mut trip)
                    if trip.trip_id
                        == trip_id =>
                {
                    trip.status =
                        status.to_string();

                    trip
                }


                _ =>
                    CachedCurrentTrip {
                        trip_id:
                            trip_id.to_string(),

                        status:
                            status.to_string(),

                        last_position:
                            None,

                        positions:
                            Vec::new(),
                    },
            };


        self.persist_current_trip(
            username,
            &trip,
        )
    }


    pub fn update_current_trip_status(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
    ) -> Result<(), String> {

        let Some(mut trip) =
            self.load_current_trip(
                username
            )?
        else {
            return self.save_current_trip(
                username,
                trip_id,
                status,
            );
        };


        if trip.trip_id
            != trip_id
        {
            return self.save_current_trip(
                username,
                trip_id,
                status,
            );
        }


        trip.status =
            status.to_string();


        self.persist_current_trip(
            username,
            &trip,
        )
    }


    pub fn save_trip_position(
        &self,
        username: &str,
        trip_id: &str,
        status: &str,
        latitude: f64,
        longitude: f64,
    ) -> Result<(), String> {

        let timestamp =
            Self::current_timestamp()?;


        let position =
            CachedTripPosition {
                latitude,
                longitude,
                timestamp,
            };


        let cached_trip =
            self.load_current_trip(
                username
            )?;


        let mut trip =
            match cached_trip {

                Some(trip)
                    if trip.trip_id
                        == trip_id =>
                    trip,


                _ =>
                    CachedCurrentTrip {
                        trip_id:
                            trip_id.to_string(),

                        status:
                            status.to_string(),

                        last_position:
                            None,

                        positions:
                            Vec::new(),
                    },
            };


        trip.status =
            status.to_string();


        trip.last_position =
            Some(
                position.clone()
            );


        trip.positions.push(
            position
        );


        /*
         * Manteniamo solamente gli ultimi
         * punti del viaggio corrente.
         *
         * 300 posizioni con campionamento ogni
         * 30 secondi corrispondono a circa
         * 2 ore e 30 minuti di traiettoria locale.
         */
        if trip.positions.len()
            > MAX_CACHED_TRIP_POSITIONS
        {
            let first_index =
                trip.positions.len()
                    - MAX_CACHED_TRIP_POSITIONS;


            trip.positions =
                trip.positions
                    .split_off(
                        first_index
                    );
        }


        self.persist_current_trip(
            username,
            &trip,
        )
    }


    pub fn clear_current_trip(
        &self,
        username: &str,
    ) -> Result<(), String> {

        let key =
            Self::current_trip_cache_key(
                username
            );


        self.db
            .remove(
                key
            )
            .map_err(|error| {
                format!(
                    "Impossibile eliminare la cache del viaggio corrente: {}",
                    error
                )
            })?;


        self.db
            .flush()
            .map_err(|error| {
                format!(
                    "Impossibile sincronizzare la cancellazione della cache del viaggio corrente: {}",
                    error
                )
            })?;


        Ok(())
    }
}

/*
 * CACHE PERSISTENTE DEI CONDUCENTI
 *
 * Utilizzata soltanto dagli account ADMIN.
 * Le liste vengono separate per username per
 * evitare di condividere dati tra account diversi.
 */

#[derive(
    Debug,
    Clone,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct CachedDriver {
    pub user_id: String,
    pub username: String,
}


impl LocalDatabase {
    fn drivers_cache_key(username: &str) -> Vec<u8> {
        format!("drivers:{}", username).into_bytes()
    }


    /*
     * Salva l'ultima lista di conducenti
     * ottenuta con successo dal server.
     *
     * Anche una lista vuota è valida:
     * significa che non ci sono DRIVER registrati.
     */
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

        let key = Self::drivers_cache_key(admin_username);

        self.db
            .insert(key, serialized)
            .map_err(|error| {
                format!(
                    "Impossibile salvare la cache conducenti: {}",
                    error
                )
            })?;

        self.db.flush().map_err(|error| {
            format!(
                "Impossibile sincronizzare la cache conducenti: {}",
                error
            )
        })?;

        Ok(())
    }


    /*
     * Recupera l'ultima lista salvata in Sled.
     *
     * None     = nessuna lista mai salvata;
     * Some([]) = lista salvata ma senza conducenti;
     * Some(v)  = conducenti memorizzati.
     */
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
            serde_json::from_slice(value.as_ref())
                .map_err(|error| {
                    format!(
                        "Cache conducenti non valida: {}",
                        error
                    )
                })?;

        Ok(Some(drivers))
    }
}
