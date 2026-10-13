use std::{
    fs,
    path::Path,
};

use uuid::Uuid;


const TOKEN_KEY: &[u8] = b"session:token";
const USERNAME_KEY: &[u8] = b"session:username";
const ROLE_KEY: &[u8] = b"session:role";

const CLIENT_INSTANCE_ID_KEY: &[u8] =
    b"client:instance_id";


#[derive(Debug, Clone)]
pub struct StoredSession {
    pub token: String,
    pub username: String,
    pub role: String,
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
}