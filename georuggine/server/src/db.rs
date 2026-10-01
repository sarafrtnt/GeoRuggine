use rusqlite::{params, Connection, Result};

pub fn open_connection() -> Result<Connection> {
    Connection::open("../data/georuggineDB.db")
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