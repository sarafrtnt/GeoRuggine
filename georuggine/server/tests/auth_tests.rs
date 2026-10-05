use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{SystemTime, UNIX_EPOCH},
};

use rusqlite::Connection;
use tokio::sync::Mutex;
use tonic::Request;

use proto::georuggine::{
    geo_ruggine_service_server::GeoRuggineService,
    LoginRequest,
    RegisterRequest,
};

use server::{
    service::GeoRuggineServer,
    state::ServerState,
};

/*
 * Contatore globale usato per rendere univoco il nome del database
 * temporaneo anche quando più test vengono eseguiti in parallelo.
 *
 * Il timestamp da solo potrebbe non essere sufficiente se più test
 * partono nello stesso istante.
 */
static TEST_DB_COUNTER: AtomicUsize = AtomicUsize::new(0);

/*
 * Crea un database SQLite temporaneo dedicato a un singolo integration test.
 *
 * Non viene usato il database reale del progetto, così i test:
 * - non modificano dati reali;
 * - sono indipendenti tra loro;
 * - possono creare e cancellare liberamente utenti e trip.
 *
 * Viene usato un file temporaneo, invece di Connection::open_in_memory(),
 * perché le RPC aprono nuove connessioni a partire da un path.
 * Un database SQLite in memoria appartiene invece alla singola connessione
 * che lo ha creato e non sarebbe visibile alle connessioni aperte dalle RPC.
 */
fn setup_test_db() -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();

    let counter = TEST_DB_COUNTER.fetch_add(1, Ordering::SeqCst);

    /*
    * Il nome combina:
    * - process ID;
    * - timestamp;
    * - contatore incrementale.
    *
    * Questo riduce il rischio che due test concorrenti utilizzino
    * accidentalmente lo stesso file SQLite.
    */
    let db_path = std::env::temp_dir().join(format!(
        "georuggine_test_{}_{}_{}.db",
        std::process::id(),
        timestamp,
        counter
    ));

    let conn = Connection::open(&db_path).unwrap();

    conn.execute(
        "CREATE TABLE users (
            ID INTEGER PRIMARY KEY AUTOINCREMENT,
            username TEXT NOT NULL UNIQUE,
            hash TEXT NOT NULL
        )",
        [],
    )
    .unwrap();

    conn.execute(
        "CREATE TABLE trip (
            tripID INTEGER PRIMARY KEY AUTOINCREMENT,
            ClientID INTEGER NOT NULL,
            start_time TEXT NOT NULL,
            end_time TEXT,
            FOREIGN KEY (ClientID) REFERENCES users(ID)
        )",
        [],
    )
    .unwrap();

    /*
    * Chiudiamo esplicitamente la connessione usata per creare lo schema
    * prima di lasciare che il service apra nuove connessioni sullo stesso file.
    *
    * Questo è particolarmente utile su Windows, dove un file SQLite ancora
    * aperto può impedire successive operazioni di accesso o cancellazione.
    */
    drop(conn);

    db_path
}

/*
 * Creo un'istanza del vero servizio GeoRuggineServer
 * configurata per utilizzare il database temporaneo.
 */
fn setup_test_service(db_path: &PathBuf) -> GeoRuggineServer {
    GeoRuggineServer {
        state: Arc::new(Mutex::new(ServerState::new())),
        sessions: Arc::new(Mutex::new(HashMap::new())),
        db_path: db_path.to_string_lossy().to_string(),
    }
}

#[tokio::test]
async fn register_creates_user_successfully() {
    /*
     * Verifica che una richiesta di registrazione valida
     * crei correttamente un nuovo utente.
     */

    let db_path = setup_test_db();
    let service = setup_test_service(&db_path);

    let response = service
        .register(Request::new(RegisterRequest {
            username: "test_user".to_string(),
            password: "password123".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    assert!(response.success);
    assert_eq!(response.message, "Registrazione riuscita");
    assert!(response.user_id > 0);

    /*
    * Distruggiamo prima il service e poi eliminiamo il database temporaneo.
    * L'ordine evita che rimangano riferimenti attivi al file durante
    * la cancellazione, soprattutto su Windows.
    */
    drop(service);
    fs::remove_file(db_path).unwrap();
}

#[tokio::test]
async fn duplicate_registration_is_rejected() {
    /*
     * Verifica che non sia possibile registrare due utenti
     * utilizzando lo stesso username.
     */

    let db_path = setup_test_db();
    let service = setup_test_service(&db_path);

    service
        .register(Request::new(RegisterRequest {
            username: "test_user".to_string(),
            password: "password123".to_string(),
        }))
        .await
        .unwrap();

    let response = service
        .register(Request::new(RegisterRequest {
            username: "test_user".to_string(),
            password: "altra_password".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    assert!(!response.success);
    assert_eq!(response.message, "Username già esistente");
    assert_eq!(response.user_id, 0);

    drop(service);
    fs::remove_file(db_path).unwrap();
}

#[tokio::test]
async fn login_with_correct_credentials_succeeds() {
    /*
     * Verifica che un utente registrato possa effettuare
     * correttamente il login e ricevere un session token.
     */

    let db_path = setup_test_db();
    let service = setup_test_service(&db_path);

    let register_response = service
        .register(Request::new(RegisterRequest {
            username: "test_user".to_string(),
            password: "password123".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    let login_response = service
        .login(Request::new(LoginRequest {
            username: "test_user".to_string(),
            password: "password123".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    assert!(login_response.success);
    assert_eq!(login_response.message, "Login riuscito");
    assert_eq!(login_response.user_id, register_response.user_id);
    assert!(!login_response.session_token.is_empty());

    drop(service);
    fs::remove_file(db_path).unwrap();
}

#[tokio::test]
async fn login_with_wrong_password_is_rejected() {
    /*
     * Verifica che il login venga rifiutato quando
     * la password fornita non corrisponde a quella registrata.
     */

    let db_path = setup_test_db();
    let service = setup_test_service(&db_path);

    service
        .register(Request::new(RegisterRequest {
            username: "test_user".to_string(),
            password: "password_corretta".to_string(),
        }))
        .await
        .unwrap();

    let response = service
        .login(Request::new(LoginRequest {
            username: "test_user".to_string(),
            password: "password_sbagliata".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    assert!(!response.success);
    assert_eq!(response.message, "Password errata");
    assert_eq!(response.user_id, 0);
    assert!(response.session_token.is_empty());

    drop(service);
    fs::remove_file(db_path).unwrap();
}

#[tokio::test]
async fn login_with_unknown_user_is_rejected() {
    /*
     * Verifica che il login venga rifiutato quando
     * lo username non esiste nel database.
     */

    let db_path = setup_test_db();
    let service = setup_test_service(&db_path);

    let response = service
        .login(Request::new(LoginRequest {
            username: "utente_inesistente".to_string(),
            password: "password123".to_string(),
        }))
        .await
        .unwrap()
        .into_inner();

    assert!(!response.success);
    assert_eq!(response.message, "Utente non trovato");
    assert_eq!(response.user_id, 0);
    assert!(response.session_token.is_empty());

    drop(service);
    fs::remove_file(db_path).unwrap();
}