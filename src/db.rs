//! Database setup: schema creation and the one-time CSV import.

use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS wines (
    id      INTEGER PRIMARY KEY,
    name    TEXT NOT NULL,
    grape   TEXT,
    region  TEXT,
    variety TEXT,
    rating  REAL,
    notes   TEXT
);
CREATE INDEX IF NOT EXISTS idx_wines_region ON wines(region);
CREATE INDEX IF NOT EXISTS idx_wines_variety ON wines(variety);
CREATE TABLE IF NOT EXISTS api_keys (
    key_hash   TEXT PRIMARY KEY,
    email      TEXT NOT NULL UNIQUE,
    plan       TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
";

/// Open (or create) the SQLite database at `url`.
pub async fn connect(url: &str) -> Result<SqlitePool, sqlx::Error> {
    let options: SqliteConnectOptions = url.parse()?;
    let options = options.create_if_missing(true);
    // An in-memory database exists per connection, so keep a single one.
    let max = if url.contains(":memory:") { 1 } else { 5 };
    SqlitePoolOptions::new()
        .max_connections(max)
        .connect_with(options)
        .await
}

pub async fn migrate(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::raw_sql(SCHEMA).execute(pool).await?;
    Ok(())
}

/// Import the wine ratings CSV when the `wines` table is empty.
/// Returns the number of rows imported (0 when data was already present).
pub async fn import_csv_if_empty(
    pool: &SqlitePool,
    path: &Path,
) -> Result<u64, Box<dyn std::error::Error>> {
    let (count,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM wines")
        .fetch_one(pool)
        .await?;
    if count > 0 {
        return Ok(0);
    }

    // Columns: <index>,name,grape,region,variety,rating,notes
    let mut reader = csv::Reader::from_path(path)?;
    let mut tx = pool.begin().await?;
    let mut imported = 0;
    for record in reader.records() {
        let record = record?;
        let field = |i: usize| {
            record
                .get(i)
                .map(|s| s.trim().replace(['\r', '\n'], " "))
                .filter(|s| !s.is_empty())
        };
        let Some(name) = field(1) else { continue };
        let rating = field(5).and_then(|r| r.parse::<f64>().ok());
        sqlx::query(
            "INSERT INTO wines (name, grape, region, variety, rating, notes)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(name)
        .bind(field(2))
        .bind(field(3))
        .bind(field(4))
        .bind(rating)
        .bind(field(6))
        .execute(&mut *tx)
        .await?;
        imported += 1;
    }
    tx.commit().await?;
    Ok(imported)
}
