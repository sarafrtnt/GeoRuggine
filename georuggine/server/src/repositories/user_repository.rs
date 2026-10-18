use sqlx::PgPool;
use uuid::Uuid;

use crate::models::user::User;

/*
 * Dati minimi di un conducente per l'interfaccia ADMIN.
 * Non include password_hash.
 */
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DriverInfo {
    pub id: Uuid,
    pub username: String,
}


#[derive(Clone)]
pub struct UserRepository {
    pool: PgPool,
}


impl UserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }


    /*
     * Crea un normale utente DRIVER.
     *
     * Il ruolo non viene ricevuto dal client:
     * PostgreSQL applica il valore di default DRIVER.
     */
    pub async fn create_user(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<User, sqlx::Error> {
        sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (
                username,
                password_hash
            )
            VALUES ($1, $2)
            RETURNING
                id,
                username,
                password_hash,
                role,
                created_at
            "#,
        )
        .bind(username)
        .bind(password_hash)
        .fetch_one(&self.pool)
        .await
    }


    // Crea un account ADMIN tramite provisioning riservato.
    // Non viene richiamato dalla registrazione pubblica.
    pub async fn create_admin(
        &self,
        username: &str,
        password_hash: &str,
    ) -> Result<User, sqlx::Error> {
        sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (
                username,
                password_hash,
                role
            )
            VALUES ($1, $2, 'ADMIN')
            RETURNING
                id,
                username,
                password_hash,
                role,
                created_at
            "#,
        )
        .bind(username)
        .bind(password_hash)
        .fetch_one(&self.pool)
        .await
    }


    /*
     * Cerca un utente tramite username.
     */
    pub async fn find_by_username(
        &self,
        username: &str,
    ) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(
            r#"
            SELECT
                id,
                username,
                password_hash,
                role,
                created_at
            FROM users
            WHERE username = $1
            "#,
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await
    }


    /*
     * Cerca un utente tramite UUID.
     *
     * Ci servirà anche nella messaggistica per verificare
     * esplicitamente che il destinatario di un direct
     * message esista.
     */
    pub async fn find_by_id(
        &self,
        user_id: uuid::Uuid,
    ) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>(
            r#"
            SELECT
                id,
                username,
                password_hash,
                role,
                created_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
    }

    /*
     * Restituisce i conducenti registrati in ordine alfabetico.
     * L'autorizzazione ADMIN deve essere verificata dal controller RPC.
     */
    pub async fn get_drivers(
        &self,
    ) -> Result<Vec<DriverInfo>, sqlx::Error> {
        sqlx::query_as::<_, DriverInfo>(
            r#"
            SELECT
                id,
                username
            FROM users
            WHERE role = 'DRIVER'
            ORDER BY username ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await
    }

}