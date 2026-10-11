use std::fmt;

use argon2::{
    password_hash::{
        rand_core::OsRng,
        PasswordHash,
        PasswordHasher,
        PasswordVerifier,
        SaltString,
    },
    Argon2,
};

use jsonwebtoken::{
    decode,
    encode,
    DecodingKey,
    EncodingKey,
    Header,
    Validation,
};

use serde::{
    Deserialize,
    Serialize,
};

use uuid::Uuid;

use crate::{
    models::user::User,
    repositories::user_repository::UserRepository,
};




#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    
    pub uid: String,

    pub role: String,

    pub exp: usize,

    pub iat: usize,
}


#[derive(Debug)]
pub enum AuthError {
    InvalidInput(String),

    UsernameAlreadyExists,

    InvalidCredentials,

    Database(sqlx::Error),

    PasswordHash(String),

    Token(String),

    InvalidUserId(String),
}


impl fmt::Display for AuthError {
    fn fmt(
        &self,
        formatter: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        match self {
            AuthError::InvalidInput(message) => {
                write!(formatter, "{}", message)
            }

            AuthError::UsernameAlreadyExists => {
                write!(formatter, "Username already in use")
            }

            AuthError::InvalidCredentials => {
                write!(formatter, "Invalid credentials")
            }

            AuthError::Database(error) => {
                write!(formatter, "Database error: {}", error)
            }

            AuthError::PasswordHash(error) => {
                write!(formatter, "Password hash error: {}", error)
            }

            AuthError::Token(error) => {
                write!(formatter, "Token error: {}", error)
            }

            AuthError::InvalidUserId(error) => {
                write!(formatter, "Invalid user id in token: {}", error)
            }
        }
    }
}


impl std::error::Error for AuthError {}


#[derive(Clone)]
pub struct AuthService {
    user_repository: UserRepository,
    jwt_secret: String, // Chiave segreta per la firma dei token JWT
}


impl AuthService {
    pub fn new(
        user_repository: UserRepository,
        jwt_secret: String, //la chiave segreta viene passata come parametro così si potrà leggere dal file .env all'avvio del server
    ) -> Self {
        Self {
            user_repository,
            jwt_secret,
        }
    }


    /*
     * Registra un nuovo utente.
     *
     * Tutti gli utenti registrati tramite questa API
     * ricevono dal database il ruolo DRIVER.
     */
    pub async fn register(
        &self,
        username: &str,
        password: &str,
    ) -> Result<User, AuthError> {
        /*
         * Normalizziamo lo username una sola volta.
         *
         * In questo modo:
         *
         * "sara"
         * " sara "
         *
         * vengono trattati come lo stesso username.
         */
        let username =
            username.trim();


        if username.is_empty() {
            return Err(
                AuthError::InvalidInput(
                    "Username cannot be empty"
                        .to_string(),
                )
            );
        }


        if password.is_empty() {
            return Err(
                AuthError::InvalidInput(
                    "Password cannot be empty"
                        .to_string(),
                )
            );
        }


        /*
         * Verifichiamo se lo username esiste già.
         *
         * È importante distinguere:
         *
         * Ok(Some(_)) -> username già utilizzato;
         * Ok(None)    -> possiamo procedere;
         * Err(...)    -> errore DB da propagare.
         */
        match self
            .user_repository
            .find_by_username(
                username
            )
            .await
        {
            Ok(Some(_)) => {
                return Err(
                    AuthError::UsernameAlreadyExists
                );
            }

            Ok(None) => {}

            Err(error) => {
                return Err(
                    AuthError::Database(
                        error
                    )
                );
            }
        }


        /*
         * Generiamo un salt casuale
         * e calcoliamo l'hash Argon2.
         */
        let salt =
            SaltString::generate(
                &mut OsRng
            );


        let password_hash =
            Argon2::default()
                .hash_password(
                    password.as_bytes(),
                    &salt,
                )
                .map_err(
                    |error| {
                        AuthError::PasswordHash(
                            error.to_string()
                        )
                    }
                )?
                .to_string();


        /*
         * Il database assegna automaticamente
         * role = DRIVER.
         *
         * Rimane inoltre attivo il vincolo UNIQUE
         * sullo username, che protegge anche da
         * registrazioni concorrenti.
         */
        self.user_repository
            .create_user(
                username,
                &password_hash,
            )
            .await
            .map_err(
                AuthError::Database
            )
    }


    /*
     * Login dell'utente.
     *
     * Se le credenziali sono valide viene
     * generato un JWT valido per 24 ore.
     */
    pub async fn login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<String, AuthError> {
        let username =
            username.trim();


        if username.is_empty()
            || password.is_empty()
        {
            return Err(
                AuthError::InvalidCredentials
            );
        }


        let user =
            self.user_repository
                .find_by_username(
                    username
                )
                .await
                .map_err(
                    AuthError::Database
                )?
                .ok_or(
                    AuthError::InvalidCredentials
                )?;


        let parsed_hash =
            PasswordHash::new(
                &user.password_hash
            )
            .map_err(
                |error| {
                    AuthError::PasswordHash(
                        error.to_string()
                    )
                }
            )?;


        Argon2::default()
            .verify_password(
                password.as_bytes(),
                &parsed_hash,
            )
            .map_err(
                |_| {
                    AuthError::InvalidCredentials
                }
            )?;


        let now =
            chrono::Utc::now();


        let expiration =
            now
                .checked_add_signed(
                    chrono::Duration::hours(24)
                )
                .expect(
                    "valid timestamp"
                )
                .timestamp()
                as usize;


        let claims =
            Claims {
                sub:
                    user.username,

                uid:
                    user.id.to_string(),

                role:
                    user.role,

                exp:
                    expiration,

                iat:
                    now.timestamp()
                        as usize,
            };


        encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(
                self.jwt_secret.as_bytes()
            ),
        )
        .map_err(
            |error| {
                AuthError::Token(
                    error.to_string()
                )
            }
        )
    }


    /*
     * Verifica un JWT e restituisce
     * tutti i Claims contenuti.
     */
    pub fn verify_token(
        &self,
        token: &str,
    ) -> Result<Claims, AuthError> {
        let validation =
            Validation::default();


        let token_data =
            decode::<Claims>(
                token,
                &DecodingKey::from_secret(
                    self.jwt_secret.as_bytes()
                ),
                &validation,
            )
            .map_err(
                |error| {
                    AuthError::Token(
                        format!(
                            "Invalid token: {}",
                            error
                        )
                    )
                }
            )?;


        Ok(
            token_data.claims
        )
    }


    /*
     * Restituisce direttamente lo UUID
     * dell'utente contenuto nel JWT.
     */
    pub fn user_id_from_token(
        &self,
        token: &str,
    ) -> Result<Uuid, AuthError> {
        let claims =
            self.verify_token(
                token
            )?;


        Uuid::parse_str(
            &claims.uid
        )
        .map_err(
            |error| {
                AuthError::InvalidUserId(
                    error.to_string()
                )
            }
        )
    }


    /*
     * Restituisce il ruolo presente nel JWT.
     *
     * Ci servirà per proteggere le RPC
     * riservate all'amministratore.
     */
    pub fn role_from_token(
        &self,
        token: &str,
    ) -> Result<String, AuthError> {
        let claims =
            self.verify_token(
                token
            )?;


        Ok(
            claims.role
        )
    }


    /*
     * Utility per verificare direttamente
     * se il token appartiene a un ADMIN.
     */
    pub fn is_admin_token(
        &self,
        token: &str,
    ) -> Result<bool, AuthError> {
        let role =
            self.role_from_token(
                token
            )?;


        Ok(
            role.eq_ignore_ascii_case(
                "ADMIN"
            )
        )
    }
}