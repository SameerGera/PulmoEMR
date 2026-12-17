use std::sync::Mutex;

use rusqlite::{Connection, Transaction};

use crate::db;
use crate::error::AppError;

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
}
