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
    pub exp: usize,
    pub iat: usize,
}


#[derive(Clone)]
pub struct AuthService {
    user_repository: UserRepository,
}


impl AuthService {
    pub fn new(
        user_repository: UserRepository,
    ) -> Self {
        Self {
            user_repository,
        }
    }


    pub async fn register(
        &self,
        username: &str,
        password: &str,
    ) -> Result<User, String> {
        if username.trim().is_empty()
            || password.is_empty()
        {
            return Err(
                "Username and password cannot be empty"
                    .to_string()
            );
        }

        if let Ok(Some(_)) =
            self.user_repository
                .find_by_username(username)
                .await
        {
            return Err(
                "Username already in use"
                    .to_string()
            );
        }

        /*
         * Stesso approccio del progetto Ruggine:
         * generazione esplicita del salt.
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
                    |error| error.to_string()
                )?
                .to_string();

        self.user_repository
            .create_user(
                username,
                &password_hash,
            )
            .await
            .map_err(
                |error| error.to_string()
            )
    }


    pub async fn login(
        &self,
        username: &str,
        password: &str,
    ) -> Result<String, String> {
        let user_result =
            self.user_repository
                .find_by_username(username)
                .await;

        match user_result {
            Ok(Some(user)) => {
                let parsed_hash =
                    PasswordHash::new(
                        &user.password_hash
                    )
                    .map_err(
                        |error|
                            error.to_string()
                    )?;

                let valid =
                    Argon2::default()
                        .verify_password(
                            password.as_bytes(),
                            &parsed_hash,
                        );

                match valid {
                    Ok(_) => {
                        let now =
                            chrono::Utc::now();

                        /*
                         * Come nel loro progetto:
                         * token valido 24 ore.
                         */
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
                                    user.username
                                        .clone(),

                                uid:
                                    user.id
                                        .to_string(),

                                exp:
                                    expiration,

                                iat:
                                    now.timestamp()
                                        as usize,
                            };

                        let token =
                            encode(
                                &Header::default(),
                                &claims,
                                &EncodingKey::from_secret(
                                    "secret".as_ref()
                                ),
                            )
                            .map_err(
                                |error|
                                    error.to_string()
                            )?;

                        Ok(token)
                    }

                    Err(_) => Err(
                        "Invalid credentials"
                            .to_string()
                    ),
                }
            }

            Ok(None) => Err(
                "Invalid credentials"
                    .to_string()
            ),

            Err(error) =>
                Err(
                    error.to_string()
                ),
        }
    }


    /*
     * Verifica il JWT e restituisce
     * tutti i claims.
     *
     * Questo ci permette di recuperare
     * direttamente sia username sia UUID.
     */
    pub fn verify_token(
        &self,
        token: &str,
    ) -> Result<Claims, String> {
        let validation =
            Validation::default();

        let decoding_key =
            DecodingKey::from_secret(
                "secret".as_ref()
            );

        let token_data =
            decode::<Claims>(
                token,
                &decoding_key,
                &validation,
            )
            .map_err(
                |error|
                    format!(
                        "Invalid token: {}",
                        error
                    )
            )?;

        Ok(token_data.claims)
    }


    /*
     * Utility per ottenere direttamente
     * lo UUID contenuto nel JWT.
     */
    pub fn user_id_from_token(
        &self,
        token: &str,
    ) -> Result<Uuid, String> {
        let claims =
            self.verify_token(token)?;

        Uuid::parse_str(
            &claims.uid
        )
        .map_err(
            |error|
                format!(
                    "Invalid user id in token: {}",
                    error
                )
        )
    }
}