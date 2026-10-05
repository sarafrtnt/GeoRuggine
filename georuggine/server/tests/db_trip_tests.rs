use rusqlite::{params, Connection};

use server::db;


// Crea un database SQLite temporaneo in memoria contenente solo le tabelle necessarie per testare i trip.
fn setup_test_db() -> Connection {
    let conn = Connection::open_in_memory().unwrap();

    // Abilita i vincoli di foreign key anche nel database di test.
    conn.execute("PRAGMA foreign_keys = ON", [])
        .unwrap();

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

    // Inserisce un utente di test
    // Essendo il primo record inserito, avrà ID = 1
    conn.execute(
        "INSERT INTO users (username, hash)
         VALUES ('test_user', 'fake_hash')",
        [],
    )
    .unwrap();

    conn
}


// -----------------------------------------------------------------------------
// TEST CREATE_TRIP
// -----------------------------------------------------------------------------

// Verifica che create_trip inserisca realmente un nuovo record nella tabella trip associandolo all'utente indicato.
#[test]
fn create_trip_creates_record() {
    let conn = setup_test_db();

    let trip_id = db::create_trip(&conn, 1)
        .unwrap();

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*)
             FROM trip
             WHERE tripID = ?1
             AND ClientID = ?2",
            params![trip_id, 1],
            |row| row.get(0),
        )
        .unwrap();

    assert_eq!(count, 1);
}


// Verifica che create_trip restituisca correttamente l'identificativo generato automaticamente dal database.
#[test]
fn create_trip_returns_correct_id() {
    let conn = setup_test_db();

    let first_trip_id = db::create_trip(&conn, 1)
        .unwrap();

    // Chiudiamo il primo trip per simulare un secondo viaggio
    db::end_trip(&conn, first_trip_id)
        .unwrap();

    let second_trip_id = db::create_trip(&conn, 1)
        .unwrap();

    assert_eq!(first_trip_id, 1);
    assert_eq!(second_trip_id, 2);
}


// Verifica che un trip appena creato abbia:
// - start_time valorizzato
// - end_time ancora NULL
#[test]
fn create_trip_initializes_times_correctly() {
    let conn = setup_test_db();

    let trip_id = db::create_trip(&conn, 1)
        .unwrap();

    let (start_time, end_time): (String, Option<String>) = conn
        .query_row(
            "SELECT start_time, end_time
             FROM trip
             WHERE tripID = ?1",
            params![trip_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                ))
            },
        )
        .unwrap();

    assert!(!start_time.is_empty());
    assert!(end_time.is_none());
}


// Verifica che trip appartenenti a utenti diversi vengano associati al ClientID corretto.
#[test]
fn trips_are_associated_with_correct_users() {
    let conn = setup_test_db();

    // Inseriamo un secondo utente, che avrà ID = 2
    conn.execute(
        "INSERT INTO users (username, hash)
         VALUES ('second_user', 'fake_hash_2')",
        [],
    )
    .unwrap();

    let trip_user_1 = db::create_trip(&conn, 1)
        .unwrap();

    let trip_user_2 = db::create_trip(&conn, 2)
        .unwrap();

    let client_id_1: i64 = conn
        .query_row(
            "SELECT ClientID
             FROM trip
             WHERE tripID = ?1",
            params![trip_user_1],
            |row| row.get(0),
        )
        .unwrap();

    let client_id_2: i64 = conn
        .query_row(
            "SELECT ClientID
             FROM trip
             WHERE tripID = ?1",
            params![trip_user_2],
            |row| row.get(0),
        )
        .unwrap();

    assert_eq!(client_id_1, 1);
    assert_eq!(client_id_2, 2);
}


// Verifica che create_trip fallisca quando ClientID non corrisponde ad alcun utente esistente.
// Il test controlla quindi anche il corretto funzionamento del vincolo di foreign key.
#[test]
fn create_trip_fails_for_unknown_user() {
    let conn = setup_test_db();

    let result = db::create_trip(&conn, 999);

    assert!(result.is_err());
}


// -----------------------------------------------------------------------------
// TEST END_TRIP
// -----------------------------------------------------------------------------

// Verifica che end_trip trovi un trip esistente, lo chiuda correttamente e restituisca true.
#[test]
fn end_trip_returns_true_for_existing_trip() {
    let conn = setup_test_db();

    let trip_id = db::create_trip(&conn, 1)
        .unwrap();

    let result = db::end_trip(&conn, trip_id)
        .unwrap();

    assert!(result);
}


// Verifica che end_trip valorizzi effettivamente il campo end_time del trip chiuso.
#[test]
fn end_trip_sets_end_time() {
    let conn = setup_test_db();

    let trip_id = db::create_trip(&conn, 1)
        .unwrap();

    db::end_trip(&conn, trip_id)
        .unwrap();

    let end_time: Option<String> = conn
        .query_row(
            "SELECT end_time
             FROM trip
             WHERE tripID = ?1",
            params![trip_id],
            |row| row.get(0),
        )
        .unwrap();

    assert!(end_time.is_some());
}


// Verifica che end_trip restituisca false se il trip indicato non esiste nel database.
#[test]
fn end_trip_returns_false_for_unknown_trip() {
    let conn = setup_test_db();

    let result = db::end_trip(&conn, 999)
        .unwrap();

    assert!(!result);
}


// Verifica che un trip già chiuso non possa essere chiuso una seconda volta.
// La prima chiamata deve restituire true, mentre la seconda deve restituire false.
#[test]
fn end_trip_returns_false_if_already_closed() {
    let conn = setup_test_db();

    let trip_id = db::create_trip(&conn, 1)
        .unwrap();

    let first_result = db::end_trip(&conn, trip_id)
        .unwrap();

    let second_result = db::end_trip(&conn, trip_id)
        .unwrap();

    assert!(first_result);
    assert!(!second_result);
}