use rusqlite::{params, Connection, Result};

/*
 * Permette di aprire una connessione SQLite specificando
 * esplicitamente il percorso del database.
 *
 * In questo modo il server può usare il database reale
 * durante l'esecuzione normale e un database temporaneo
 * durante gli integration test, senza modificare la logica
 * delle RPC.
 */
pub fn open_connection_at(
    path: &str,
) -> Result<Connection> {
    Connection::open(path)
}

/*
 * Mantiene il comportamento standard del server:
 * apre il database reale del progetto.
 */
pub fn open_connection() -> Result<Connection> {
    open_connection_at("../data/georuggineDB.db")
}

pub fn create_user(
    conn: &Connection,
    username: &str,
    hash: &str,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO users (username, hash)
         VALUES (?1, ?2)",
        params![username, hash],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn find_user_by_username(
    conn: &Connection,
    username: &str,
) -> Result<Option<(i64, String)>> {
    let mut stmt = conn.prepare(
        "SELECT ID, hash
         FROM users
         WHERE username = ?1"
    )?;

    let mut rows = stmt.query(params![username])?;

    if let Some(row) = rows.next()? {
        Ok(Some((
            row.get(0)?,
            row.get(1)?,
        )))
    } else {
        Ok(None)
    }
}


// gestione trip

/*
 * [create_trip]
 * 1. creare il record trip nel database
 *    trip_id; (autoincrementale)
 * 2. impostare start_time (datetime('now'))
 * [end_trip]
 * 3. chiudere il trip impostando end_time, verificando avvenuta modifica
 */

pub fn create_trip(
    conn: &Connection,
    user_id: i64,
) -> Result<i64> {
    conn.execute(
        "INSERT INTO trip (ClientID, start_time)
         VALUES (?1, datetime('now'))",
        params![user_id],
    )?;

    Ok(conn.last_insert_rowid())
}

pub fn end_trip(
    conn: &Connection,
    trip_id: i64,
) -> Result<bool> {
    let rows_updated = conn.execute(
        "UPDATE trip
         SET end_time = datetime('now')
         WHERE tripID = ?1
         AND end_time IS NULL",
        params![trip_id],
    )?;

    // se una riga è stata aggiornata, vuol dire che il trip esisteva ed è stato chiuso correttamente
    Ok(rows_updated == 1) 
}
