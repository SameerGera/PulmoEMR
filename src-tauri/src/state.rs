use std::sync::Mutex;

use rusqlite::{Connection, Transaction};

use crate::db;
use crate::error::AppError;

pub struct CachedToken {
    pub access_token: String,
    pub expires_at: i64,
}

pub struct CloudAuthCache(pub Mutex<Option<CachedToken>>);

impl CloudAuthCache {
    pub fn new() -> Self {
        Self(Mutex::new(None))
    }
}

pub struct CloudOpGuard(pub tokio::sync::Mutex<()>);

impl CloudOpGuard {
    pub fn new() -> Self {
        Self(tokio::sync::Mutex::new(()))
    }
}

pub struct Db(Mutex<Connection>);

impl Db {
    pub fn new(conn: Connection) -> Self {
        Self(Mutex::new(conn))
    }

    pub fn with_conn<T>(
        &self,
        f: impl FnOnce(&Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let conn = self
            .0
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        f(&conn)
    }

    pub fn with_immediate<T>(
        &self,
        f: impl FnOnce(&Transaction) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut conn = self
            .0
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        db::with_immediate(&mut conn, f)
    }

    pub fn with_conn_mut<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut conn = self
            .0
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        f(&mut conn)
    }

    pub fn replace(&self, next: Connection) -> Result<(), AppError> {
        let mut conn = self
            .0
            .lock()
            .map_err(|_| AppError::db("database lock poisoned"))?;
        *conn = next;
        Ok(())
    }
}
