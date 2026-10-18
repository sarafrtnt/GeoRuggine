use std::io::{self, Write};

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHasher, SaltString},
    Argon2,
};

use sqlx::PgPool;

use server::repositories::user_repository::UserRepository;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Carica le variabili dal file .env, se presente.
    dotenvy::dotenv().ok();

    // Recupera la configurazione del database.
    let database_url = std::env::var("DATABASE_URL")
        .expect("Variabile DATABASE_URL non configurata");

    // Stabilisce la connessione con PostgreSQL.
    let pool = PgPool::connect(&database_url).await?;

    // Prepara il repository per gestire gli utenti.
    let user_repository = UserRepository::new(pool);

    println!("Connessione a PostgreSQL riuscita");

    // Richiede lo username del nuovo amministratore.
    print!("Username ADMIN: ");
    io::stdout().flush()?;

    let mut username = String::new();
    io::stdin().read_line(&mut username)?;

    let username = username.trim();

    if username.is_empty() {
        return Err("Lo username non può essere vuoto".into());
    }

    // Richiede la password senza mostrarla sul terminale.
    let password = rpassword::prompt_password("Password ADMIN: ")?;

    if password.is_empty() {
        return Err("La password non può essere vuota".into());
    }

    // Richiede una seconda volta la password per evitare errori.
    let password_confirmation =
        rpassword::prompt_password("Conferma password ADMIN: ")?;

    if password != password_confirmation {
        return Err("Le password non coincidono".into());
    }

    // Genera un salt casuale per la password.
    let salt = SaltString::generate(&mut OsRng);

    // Calcola l'hash della password usando Argon2.
    let password_hash = Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|error| format!("Errore durante l'hashing della password: {}", error))?
        .to_string();

    // Crea l'account ADMIN nel database.
    let admin = user_repository
        .create_admin(username, &password_hash)
        .await?;

    println!(
        "Account ADMIN '{}' creato correttamente!",
        admin.username
    );


    Ok(())
}