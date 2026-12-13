#![forbid(unsafe_code)]

use std::error::Error;
use std::io;

use rusqlite::Connection;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let mut db = Connection::open(&path)?;
    let mode: String = db.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    assert_eq!(mode, "wal");

    let migration = db.transaction()?;
    migration.execute_batch(include_str!("../../fixture.sql"))?;
    migration.commit()?;

    let discarded = db.transaction()?;
    discarded.execute("INSERT INTO search_files VALUES ('report discarded')", [])?;
    discarded.rollback()?;
    let saved = db.transaction()?;
    saved.execute("INSERT INTO search_files VALUES ('report final')", [])?;
    saved.commit()?;
    drop(db);

    let reopened = Connection::open(&path)?;
    let version: i64 = reopened.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let mut query = reopened.prepare("SELECT name FROM search_files WHERE search_files MATCH ?1")?;
    let names = query.query_map(["report"], |row| row.get::<_, String>(0))?;
    assert_eq!(version, 1);
    assert_eq!(names.collect::<Result<Vec<_>, _>>()?, ["report final"]);
    Ok(())
}
