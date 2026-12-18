use rusqlite::{Transaction, TransactionBehavior};

use crate::db::now_iso;
use crate::error::AppError;

pub const LATEST_MIGRATION_VERSION: i64 = 3;

const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("migrations/001_initial_schema.sql")),
    (2, include_str!("migrations/002_cloud_backup.sql")),
    (3, include_str!("migrations/003_patient_archive.sql")),
];

pub fn run(conn: &mut rusqlite::Connection) -> Result<(), AppError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        );",
    )?;
    for (version, sql) in MIGRATIONS {
        if !migration_applied(&tx, *version)? {
            tx.execute_batch(sql)?;
            tx.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                rusqlite::params![version, now_iso()],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn migration_applied(tx: &Transaction, version: i64) -> Result<bool, AppError> {
    match tx.query_row(
        "SELECT version FROM schema_migrations WHERE version = ?1",
        [version],
        |row| row.get::<_, i64>(0),
    ) {
        Ok(_) => Ok(true),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(err) => Err(err.into()),
    }
}
