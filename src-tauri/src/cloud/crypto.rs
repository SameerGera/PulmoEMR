use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::Argon2;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use rand::RngCore;
use rusqlite::{Connection, OpenFlags};
use uuid::Uuid;

use crate::db::migrate::LATEST_MIGRATION_VERSION;
use crate::error::AppError;

const MAGIC: &[u8; 8] = b"PEMR0001";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const HEADER_LEN: usize = 8 + SALT_LEN + NONCE_LEN;

pub struct TempFileGuard {
    path: PathBuf,
}

impl TempFileGuard {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn backup_tmp_dir(root: &Path) -> Result<PathBuf, AppError> {
    let dir = root.join("backup-tmp");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn prune_backup_tmp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn temp_path(dir: &Path, prefix: &str, ext: &str) -> PathBuf {
    let stamp = chrono::Utc::now().format("%Y%m%d%H%M%S");
    dir.join(format!("{prefix}_{stamp}_{}.{ext}", Uuid::new_v4()))
}

pub fn vacuum_snapshot(conn: &Connection, dest: &Path) -> Result<(), AppError> {
    if dest.exists() {
        fs::remove_file(dest)?;
    }
    let dest_text = dest.to_string_lossy().replace('\\', "/");
    conn.execute("VACUUM INTO ?1", [dest_text])?;
    Ok(())
}

pub fn encrypt_bytes(plain: &[u8], passphrase: &str) -> Result<Vec<u8>, AppError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(plain).map_err(|err| AppError::io(err.to_string()))?;
    let compressed = encoder.finish().map_err(|err| AppError::io(err.to_string()))?;

    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| AppError::validation("Could not start encryption"))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, compressed.as_ref())
        .map_err(|_| AppError::validation("Encryption failed"))?;

    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt_bytes(payload: &[u8], passphrase: &str) -> Result<Vec<u8>, AppError> {
    if payload.len() < HEADER_LEN + 16 || &payload[..8] != MAGIC {
        return Err(AppError::validation("This file is not a PulmoEMR encrypted backup"));
    }
    let salt = &payload[8..24];
    let nonce_bytes = &payload[24..36];
    let ciphertext = &payload[36..];
    let key = derive_key(passphrase, salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| AppError::validation("Could not start decryption"))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let compressed = cipher.decrypt(nonce, ciphertext).map_err(|_| {
        AppError::validation("Wrong passphrase. The backup could not be decrypted.")
    })?;
    let mut decoder = GzDecoder::new(compressed.as_slice());
    let mut plain = Vec::new();
    decoder
        .read_to_end(&mut plain)
        .map_err(|_| AppError::validation("The backup payload is damaged"))?;
    Ok(plain)
}

pub fn verify_sqlite_snapshot(bytes: &[u8], dest: &Path) -> Result<(), AppError> {
    if bytes.len() < 16 || &bytes[..16] != b"SQLite format 3\0" {
        return Err(AppError::validation("Decrypted backup is not a SQLite database"));
    }
    fs::write(dest, bytes)?;
    let conn = Connection::open_with_flags(dest, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(AppError::validation("Backup database failed the integrity check"));
    }
    let version: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    if version > LATEST_MIGRATION_VERSION {
        return Err(AppError::validation(
            "This backup was created by a newer PulmoEMR version. Update the app before restoring.",
        ));
    }
    Ok(())
}

pub fn read_file(path: &Path) -> Result<Vec<u8>, AppError> {
    let mut file = File::open(path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], AppError> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|_| AppError::validation("Could not derive the backup key"))?;
    Ok(key)
}
