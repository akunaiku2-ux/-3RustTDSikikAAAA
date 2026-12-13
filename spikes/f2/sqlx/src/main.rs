#![forbid(unsafe_code)]

use std::error::Error;
use std::io;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
    let mut db = SqliteConnection::connect_with(&options).await?;
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode = WAL").fetch_one(&mut db).await?;
    assert_eq!(mode, "wal");

    let mut migration = db.begin().await?;
    sqlx::raw_sql(include_str!("../../fixture.sql")).execute(&mut *migration).await?;
    migration.commit().await?;

    let mut discarded = db.begin().await?;
    sqlx::query("INSERT INTO search_files VALUES ('report discarded')").execute(&mut *discarded).await?;
    discarded.rollback().await?;
    let mut saved = db.begin().await?;
    sqlx::query("INSERT INTO search_files VALUES ('report final')").execute(&mut *saved).await?;
    saved.commit().await?;
    db.close().await?;

    let mut reopened = SqliteConnection::connect_with(&options).await?;
    let version: i64 = sqlx::query_scalar("PRAGMA user_version").fetch_one(&mut reopened).await?;
    let names: Vec<String> = sqlx::query_scalar("SELECT name FROM search_files WHERE search_files MATCH ?1")
        .bind("report").fetch_all(&mut reopened).await?;
    assert_eq!(version, 1);
    assert_eq!(names, ["report final"]);
    Ok(())
}
