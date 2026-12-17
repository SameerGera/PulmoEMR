pub mod migrate;
pub mod seed;

use std::path::Path;

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::error::AppError;

/// Opens clinic.db. SQLCipher (`PRAGMA key`) and backup (`VACUUM INTO` / `Connection::backup`) plug in here later.
pub fn open_clinic_db(path: &Path) -> Result<Connection, AppError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA foreign_keys = ON;
         PRAGMA synchronous = NORMAL;
         PRAGMA busy_timeout = 5000;",
    )?;
    migrate::run(&mut conn)?;
    seed::seed_if_empty(&mut conn)?;
    Ok(conn)
}

pub fn with_immediate<T>(
    conn: &mut Connection,
    f: impl FnOnce(&Transaction) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = f(&tx)?;
    tx.commit()?;
    Ok(result)
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true)
}
