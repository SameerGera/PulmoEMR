use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, State};

use crate::cloud::{crypto, drive, oauth};
use crate::db::{self, now_iso};
use crate::error::AppError;
use crate::paths;
use crate::state::{CloudAuthCache, CloudOpGuard, Db};

const MAX_ATTACHMENT_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudBackupStatus {
    pub has_oauth_config: bool,
    pub connected_email: Option<String>,
    pub has_saved_passphrase: bool,
    pub auto_backup_enabled: bool,
    pub sync_attachments_enabled: bool,
    pub synced_attachment_count: i64,
    pub pending_attachment_count: i64,
    pub last_backup_at: Option<String>,
    pub last_backup_filename: Option<String>,
    pub last_backup_size_bytes: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudBackupFile {
    pub id: String,
    pub name: String,
    pub created_time: Option<String>,
    pub size_bytes: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSummary {
    pub restored_attachments: i64,
    pub missing_on_drive: i64,
    pub failed_decrypt_attachments: i64,
}

struct CloudStateRow {
    connected_email: Option<String>,
    drive_folder_id: Option<String>,
    attachments_folder_id: Option<String>,
    auto_backup_enabled: bool,
    sync_attachments_enabled: bool,
    last_backup_at: Option<String>,
    last_backup_filename: Option<String>,
    last_backup_size_bytes: Option<i64>,
    last_error: Option<String>,
}

#[tauri::command]
pub fn get_cloud_backup_status(app: AppHandle, db: State<Db>) -> Result<CloudBackupStatus, AppError> {
    status(&app, &db)
}

#[tauri::command]
pub async fn connect_google_drive(
    app: AppHandle,
    db: State<'_, Db>,
    cache: State<'_, CloudAuthCache>,
    guard: State<'_, CloudOpGuard>,
) -> Result<CloudBackupStatus, AppError> {
    let _lock = guard
        .0
        .try_lock()
        .map_err(|_| AppError::validation("A cloud backup or restore is already in progress."))?;
    let root = paths::clinic_root(&app)?;
    let email = oauth::connect(&app, &root, &cache).await?;
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state SET connected_email = ?1, last_error = NULL, updated_at = ?2 WHERE id = 1",
            params![email, now_iso()],
        )?;
        Ok(())
    })?;
    status(&app, &db)
}

#[tauri::command]
pub async fn disconnect_google_drive(
    app: AppHandle,
    db: State<'_, Db>,
    cache: State<'_, CloudAuthCache>,
    guard: State<'_, CloudOpGuard>,
) -> Result<CloudBackupStatus, AppError> {
    let _lock = guard
        .0
        .try_lock()
        .map_err(|_| AppError::validation("A cloud backup or restore is already in progress."))?;
    oauth::revoke_refresh_token().await;
    oauth::delete_refresh_token()?;
    oauth::clear_cache(&cache)?;
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state
             SET connected_email = NULL, drive_folder_id = NULL, attachments_folder_id = NULL, updated_at = ?1
             WHERE id = 1",
            [now_iso()],
        )?;
        Ok(())
    })?;
    status(&app, &db)
}

#[tauri::command]
pub fn set_backup_passphrase(
    app: AppHandle,
    db: State<Db>,
    passphrase: String,
    remember: bool,
) -> Result<CloudBackupStatus, AppError> {
    let trimmed = passphrase.trim();
    if trimmed.len() < 8 {
        return Err(AppError::validation("Passphrase must be at least 8 characters"));
    }
    if remember {
        oauth::store_passphrase(trimmed)?;
    } else {
        oauth::delete_passphrase()?;
    }
    status(&app, &db)
}

#[tauri::command]
pub fn clear_backup_passphrase(app: AppHandle, db: State<Db>) -> Result<CloudBackupStatus, AppError> {
    oauth::delete_passphrase()?;
    status(&app, &db)
}

#[tauri::command]
pub fn set_auto_backup_enabled(app: AppHandle, db: State<Db>, enabled: bool) -> Result<CloudBackupStatus, AppError> {
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state SET auto_backup_enabled = ?1, updated_at = ?2 WHERE id = 1",
            params![if enabled { 1 } else { 0 }, now_iso()],
        )?;
        Ok(())
    })?;
    status(&app, &db)
}

#[tauri::command]
pub fn set_sync_attachments_enabled(
    app: AppHandle,
    db: State<Db>,
    enabled: bool,
) -> Result<CloudBackupStatus, AppError> {
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state SET sync_attachments_enabled = ?1, updated_at = ?2 WHERE id = 1",
            params![if enabled { 1 } else { 0 }, now_iso()],
        )?;
        Ok(())
    })?;
    status(&app, &db)
}

#[tauri::command]
pub async fn run_cloud_backup(
    app: AppHandle,
    db: State<'_, Db>,
    cache: State<'_, CloudAuthCache>,
    guard: State<'_, CloudOpGuard>,
    passphrase_override: Option<String>,
) -> Result<CloudBackupStatus, AppError> {
    let _lock = guard
        .0
        .try_lock()
        .map_err(|_| AppError::validation("A cloud backup or restore is already in progress."))?;
    match backup_inner(&app, &db, &cache, passphrase_override).await {
        Ok(()) => status(&app, &db),
        Err(err) => {
            let message = err_message(&err);
            let _ = db.with_immediate(|tx| {
                tx.execute(
                    "UPDATE cloud_backup_state SET last_error = ?1, updated_at = ?2 WHERE id = 1",
                    params![message, now_iso()],
                )?;
                Ok(())
            });
            Err(err)
        }
    }
}

#[tauri::command]
pub async fn list_cloud_backups(
    app: AppHandle,
    db: State<'_, Db>,
    cache: State<'_, CloudAuthCache>,
) -> Result<Vec<CloudBackupFile>, AppError> {
    let root = paths::clinic_root(&app)?;
    let token = require_token(&root, &db, &cache).await?;
    let folder = ensure_backup_folder(&db, &token).await?;
    let files = drive::list_db_backups(&token, &folder).await?;
    Ok(files
        .into_iter()
        .filter(|file| file.name.starts_with("pulmoemr_backup_") && file.name.ends_with(".pulmo.enc"))
        .map(|file| CloudBackupFile {
            id: file.id,
            name: file.name,
            created_time: file.created_time,
            size_bytes: file.size.and_then(|value| value.parse().ok()),
        })
        .collect())
}

#[tauri::command]
pub async fn restore_cloud_backup(
    app: AppHandle,
    db: State<'_, Db>,
    cache: State<'_, CloudAuthCache>,
    guard: State<'_, CloudOpGuard>,
    file_id: String,
    passphrase: String,
    restore_attachments: bool,
) -> Result<RestoreSummary, AppError> {
    let _lock = guard
        .0
        .try_lock()
        .map_err(|_| AppError::validation("A cloud backup or restore is already in progress."))?;
    let file_id = file_id.trim().to_string();
    if file_id.is_empty() {
        return Err(AppError::validation("Choose a backup to restore"));
    }
    let passphrase = passphrase.trim().to_string();
    if passphrase.len() < 8 {
        return Err(AppError::validation("Passphrase must be at least 8 characters"));
    }
    let root = paths::clinic_root(&app)?;
    let token = require_token(&root, &db, &cache).await?;
    let encrypted = drive::download_file(&token, &file_id).await?;
    let tmp = crypto::backup_tmp_dir(&root)?;
    let verified_path = crypto::temp_path(&tmp, "restore", "db");
    let verified = crypto::TempFileGuard::new(verified_path.clone());
    let pass = passphrase.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let plain = crypto::decrypt_bytes(&encrypted, &pass)?;
        crypto::verify_sqlite_snapshot(&plain, &verified_path)
    })
    .await
    .map_err(|err| AppError::io(err.to_string()))??;

    let captured = db.with_conn(read_state)?;
    let db_path = root.join("clinic.db");
    let bak_path = root.join("clinic.db.pre-restore.bak");
    db.replace(rusqlite::Connection::open_in_memory()?)?;
    let swap = (|| -> Result<(), AppError> {
        if db_path.exists() {
            std::fs::copy(&db_path, &bak_path)?;
        }
        remove_if_exists(&db_path)?;
        remove_if_exists(&root.join("clinic.db-wal"))?;
        remove_if_exists(&root.join("clinic.db-shm"))?;
        std::fs::copy(verified.path(), &db_path)?;
        let conn = db::open_clinic_db(&db_path)?;
        db.replace(conn)?;
        Ok(())
    })();
    if let Err(err) = swap {
        let _ = remove_if_exists(&db_path);
        let _ = remove_if_exists(&root.join("clinic.db-wal"));
        let _ = remove_if_exists(&root.join("clinic.db-shm"));
        if bak_path.exists() {
            let _ = std::fs::copy(&bak_path, &db_path);
        }
        if let Ok(conn) = db::open_clinic_db(&db_path) {
            let _ = db.replace(conn);
        }
        return Err(err);
    }
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state
             SET connected_email = ?1, drive_folder_id = ?2, attachments_folder_id = ?3,
                 auto_backup_enabled = ?4, sync_attachments_enabled = ?5, updated_at = ?6
             WHERE id = 1",
            params![
                captured.connected_email,
                captured.drive_folder_id,
                captured.attachments_folder_id,
                if captured.auto_backup_enabled { 1 } else { 0 },
                if captured.sync_attachments_enabled { 1 } else { 0 },
                now_iso()
            ],
        )?;
        Ok(())
    })?;

    let mut summary = RestoreSummary {
        restored_attachments: 0,
        missing_on_drive: 0,
        failed_decrypt_attachments: 0,
    };
    if restore_attachments {
        summary = restore_missing_attachments(&root, &db, &token, &passphrase).await?;
    }
    Ok(summary)
}

async fn backup_inner(
    app: &AppHandle,
    db: &Db,
    cache: &CloudAuthCache,
    passphrase_override: Option<String>,
) -> Result<(), AppError> {
    let root = paths::clinic_root(app)?;
    let passphrase = resolve_passphrase(passphrase_override)?;
    let token = require_token(&root, db, cache).await?;
    let folder = ensure_backup_folder(db, &token).await?;

    emit_progress(app, "Snapshotting database...", 15, None);
    let tmp = crypto::backup_tmp_dir(&root)?;
    let snap_path = crypto::temp_path(&tmp, "snap", "db");
    let snap = crypto::TempFileGuard::new(snap_path.clone());
    db.with_conn_mut(|conn| crypto::vacuum_snapshot(conn, snap.path()))?;

    emit_progress(app, "Compressing & encrypting backup...", 35, None);
    let pass = passphrase.clone();
    let snap_for_encrypt = snap.path().to_path_buf();
    let encrypted = tauri::async_runtime::spawn_blocking(move || {
        let plain = crypto::read_file(&snap_for_encrypt)?;
        crypto::encrypt_bytes(&plain, &pass)
    })
    .await
    .map_err(|err| AppError::io(err.to_string()))??;

    emit_progress(app, "Uploading encrypted database to Google Drive...", 60, None);
    let filename = format!(
        "pulmoemr_backup_{}.pulmo.enc",
        chrono::Local::now().format("%Y%m%d_%H%M%S")
    );
    let uploaded = drive::upload_bytes_resumable(&token, &folder, &filename, &encrypted).await?;
    let size = uploaded
        .size
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(encrypted.len() as i64);
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state
             SET last_backup_at = ?1, last_backup_filename = ?2, last_backup_size_bytes = ?3, last_error = NULL, updated_at = ?1
             WHERE id = 1",
            params![now_iso(), filename, size],
        )?;
        Ok(())
    })?;

    let sync = db.with_conn(|conn| {
        let row = read_state(conn)?;
        Ok(row.sync_attachments_enabled)
    })?;
    if sync {
        let skipped = sync_attachments(app, &root, db, &token, &passphrase).await?;
        if skipped > 0 {
            let message = format!("DB backed up; {skipped} attachment(s) skipped");
            db.with_immediate(|tx| {
                tx.execute(
                    "UPDATE cloud_backup_state SET last_error = ?1, updated_at = ?2 WHERE id = 1",
                    params![message, now_iso()],
                )?;
                Ok(())
            })?;
        }
    }
    emit_progress(app, "Finalizing & pruning old snapshots...", 100, None);
    drive::prune_db_backups(&token, &folder).await?;
    Ok(())
}

async fn sync_attachments(
    app: &AppHandle,
    root: &Path,
    db: &Db,
    token: &str,
    passphrase: &str,
) -> Result<i64, AppError> {
    let folder = ensure_attachments_folder(db, token).await?;
    let pending = db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT DISTINCT sha256, relative_path FROM visit_attachments
             WHERE sha256 NOT IN (SELECT sha256 FROM cloud_synced_attachments)",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    })?;
    let existing = drive::list_folder_files_map(token, &folder).await?;
    let mut skipped = 0i64;
    let total = pending.len();
    for (index, (sha256, relative)) in pending.into_iter().enumerate() {
        let percent = if total == 0 {
            95
        } else {
            (75 + ((index + 1) * 20 / total)).min(95) as u8
        };
        emit_progress(
            app,
            &format!("Syncing attachments ({}/{total})...", index + 1),
            percent,
            None,
        );
        let drive_name = format!("{sha256}.att.enc");
        if let Some(file_id) = existing.get(&drive_name) {
            let size = local_attachment_size(root, &relative).unwrap_or(0);
            upsert_synced(db, &sha256, file_id, size)?;
            continue;
        }
        let path = match safe_attachment_path(root, &relative) {
            Ok(path) => path,
            Err(_) => {
                skipped += 1;
                continue;
            }
        };
        let meta = match std::fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() <= MAX_ATTACHMENT_BYTES => meta,
            _ => {
                skipped += 1;
                continue;
            }
        };
        let pass = passphrase.to_string();
        let read_path = path.clone();
        let encrypted = match tauri::async_runtime::spawn_blocking(move || {
            let plain = crypto::read_file(&read_path)?;
            crypto::encrypt_bytes(&plain, &pass)
        })
        .await
        {
            Ok(Ok(bytes)) => bytes,
            _ => {
                skipped += 1;
                continue;
            }
        };
        match drive::upload_bytes_resumable(token, &folder, &drive_name, &encrypted).await {
            Ok(file) => upsert_synced(db, &sha256, &file.id, meta.len() as i64)?,
            Err(_) => skipped += 1,
        }
    }
    Ok(skipped)
}

async fn restore_missing_attachments(
    root: &Path,
    db: &Db,
    token: &str,
    passphrase: &str,
) -> Result<RestoreSummary, AppError> {
    let rows = db.with_conn(|conn| {
        let mut stmt = conn.prepare("SELECT DISTINCT sha256, relative_path FROM visit_attachments")?;
        let mapped = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)))?;
        let mut items = Vec::new();
        for row in mapped {
            items.push(row?);
        }
        Ok(items)
    })?;
    let mut missing = Vec::new();
    for (sha256, relative) in rows {
        if !lexical_relative_ok(&relative) {
            continue;
        }
        let path = root.join(&relative);
        if !path.is_file() {
            missing.push((sha256, relative));
        }
    }
    let mut summary = RestoreSummary {
        restored_attachments: 0,
        missing_on_drive: 0,
        failed_decrypt_attachments: 0,
    };
    if missing.is_empty() {
        return Ok(summary);
    }
    let folder = ensure_attachments_folder(db, token).await?;
    let drive_map = drive::list_folder_files_map(token, &folder).await?;
    let attachments_root = root.join("attachments");
    std::fs::create_dir_all(&attachments_root)?;
    for (sha256, relative) in missing {
        let drive_name = format!("{sha256}.att.enc");
        let Some(file_id) = drive_map.get(&drive_name) else {
            summary.missing_on_drive += 1;
            continue;
        };
        let encrypted = match drive::download_file(token, file_id).await {
            Ok(bytes) => bytes,
            Err(_) => {
                summary.failed_decrypt_attachments += 1;
                continue;
            }
        };
        let pass = passphrase.to_string();
        let expected = sha256.clone();
        let decrypted = tauri::async_runtime::spawn_blocking(move || crypto::decrypt_bytes(&encrypted, &pass))
            .await
            .map_err(|err| AppError::io(err.to_string()))?;
        let plain = match decrypted {
            Ok(bytes) => bytes,
            Err(_) => {
                summary.failed_decrypt_attachments += 1;
                continue;
            }
        };
        let digest = hex_sha256(&plain);
        if digest != expected {
            summary.failed_decrypt_attachments += 1;
            continue;
        }
        let dest = root.join(&relative);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
            let parent_canon = parent.canonicalize()?;
            let root_canon = attachments_root.canonicalize()?;
            if !parent_canon.starts_with(&root_canon) {
                summary.failed_decrypt_attachments += 1;
                continue;
            }
        }
        let tmp = dest.with_extension("restore-tmp");
        std::fs::write(&tmp, &plain)?;
        std::fs::rename(&tmp, &dest)?;
        upsert_synced(db, &sha256, file_id, plain.len() as i64)?;
        summary.restored_attachments += 1;
    }
    Ok(summary)
}

async fn require_token(root: &Path, db: &Db, cache: &CloudAuthCache) -> Result<String, AppError> {
    match oauth::access_token(root, cache).await {
        Ok(token) => Ok(token),
        Err(err) if err_message(&err) == "invalid_grant" => {
            let _ = oauth::delete_refresh_token();
            let _ = oauth::clear_cache(cache);
            let _ = db.with_immediate(|tx| {
                tx.execute(
                    "UPDATE cloud_backup_state SET connected_email = NULL, updated_at = ?1 WHERE id = 1",
                    [now_iso()],
                )?;
                Ok(())
            });
            Err(AppError::validation(
                "Google Drive access expired. Connect Google Drive again.",
            ))
        }
        Err(err) => Err(err),
    }
}

async fn ensure_backup_folder(db: &Db, token: &str) -> Result<String, AppError> {
    let stored = db.with_conn(|conn| Ok(read_state(conn)?.drive_folder_id))?;
    if let Some(id) = stored {
        if drive::file_alive(token, &id).await? {
            return Ok(id);
        }
        db.with_immediate(|tx| {
            tx.execute(
                "UPDATE cloud_backup_state SET drive_folder_id = NULL, attachments_folder_id = NULL, updated_at = ?1 WHERE id = 1",
                [now_iso()],
            )?;
            Ok(())
        })?;
    }
    let id = match drive::find_folder(token, "PulmoEMR Backups", "root").await? {
        Some(id) => id,
        None => drive::create_folder(token, "PulmoEMR Backups", "root").await?,
    };
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state SET drive_folder_id = ?1, updated_at = ?2 WHERE id = 1",
            params![id, now_iso()],
        )?;
        Ok(())
    })?;
    Ok(id)
}

async fn ensure_attachments_folder(db: &Db, token: &str) -> Result<String, AppError> {
    let parent = ensure_backup_folder(db, token).await?;
    let stored = db.with_conn(|conn| Ok(read_state(conn)?.attachments_folder_id))?;
    if let Some(id) = stored {
        if drive::file_alive(token, &id).await? {
            return Ok(id);
        }
        db.with_immediate(|tx| {
            tx.execute(
                "UPDATE cloud_backup_state SET attachments_folder_id = NULL, updated_at = ?1 WHERE id = 1",
                [now_iso()],
            )?;
            Ok(())
        })?;
    }
    let id = match drive::find_folder(token, "attachments", &parent).await? {
        Some(id) => id,
        None => drive::create_folder(token, "attachments", &parent).await?,
    };
    db.with_immediate(|tx| {
        tx.execute(
            "UPDATE cloud_backup_state SET attachments_folder_id = ?1, updated_at = ?2 WHERE id = 1",
            params![id, now_iso()],
        )?;
        Ok(())
    })?;
    Ok(id)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CloudBackupProgress {
    stage: String,
    percent: u8,
    detail: Option<String>,
}

fn emit_progress(app: &AppHandle, stage: &str, percent: u8, detail: Option<String>) {
    let _ = app.emit(
        "cloud-backup-progress",
        CloudBackupProgress {
            stage: stage.to_string(),
            percent,
            detail,
        },
    );
}

fn status(app: &AppHandle, db: &Db) -> Result<CloudBackupStatus, AppError> {
    let root = paths::clinic_root(app)?;
    let row = db.with_conn(read_state)?;
    let synced: i64 = db.with_conn(|conn| {
        conn.query_row("SELECT COUNT(*) FROM cloud_synced_attachments", [], |row| row.get(0))
            .map_err(Into::into)
    })?;
    let pending: i64 = db.with_conn(|conn| {
        conn.query_row(
            "SELECT COUNT(DISTINCT sha256) FROM visit_attachments
             WHERE sha256 NOT IN (SELECT sha256 FROM cloud_synced_attachments)",
            [],
            |row| row.get(0),
        )
        .map_err(Into::into)
    })?;
    Ok(CloudBackupStatus {
        has_oauth_config: oauth::has_oauth_config(&root),
        connected_email: row.connected_email,
        has_saved_passphrase: oauth::read_passphrase()?.is_some(),
        auto_backup_enabled: row.auto_backup_enabled,
        sync_attachments_enabled: row.sync_attachments_enabled,
        synced_attachment_count: synced,
        pending_attachment_count: pending,
        last_backup_at: row.last_backup_at,
        last_backup_filename: row.last_backup_filename,
        last_backup_size_bytes: row.last_backup_size_bytes,
        last_error: row.last_error,
    })
}

fn read_state(conn: &rusqlite::Connection) -> Result<CloudStateRow, AppError> {
    conn.query_row(
        "SELECT connected_email, drive_folder_id, attachments_folder_id, auto_backup_enabled, sync_attachments_enabled,
                last_backup_at, last_backup_filename, last_backup_size_bytes, last_error
         FROM cloud_backup_state WHERE id = 1",
        [],
        |row| {
            Ok(CloudStateRow {
                connected_email: row.get(0)?,
                drive_folder_id: row.get(1)?,
                attachments_folder_id: row.get(2)?,
                auto_backup_enabled: row.get::<_, i64>(3)? == 1,
                sync_attachments_enabled: row.get::<_, i64>(4)? == 1,
                last_backup_at: row.get(5)?,
                last_backup_filename: row.get(6)?,
                last_backup_size_bytes: row.get(7)?,
                last_error: row.get(8)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::db("Cloud backup state is missing"))
}

fn resolve_passphrase(override_value: Option<String>) -> Result<String, AppError> {
    if let Some(value) = override_value {
        let trimmed = value.trim().to_string();
        if trimmed.len() >= 8 {
            return Ok(trimmed);
        }
    }
    oauth::read_passphrase()?.ok_or_else(|| {
        AppError::validation("Save a backup passphrase, or enter one before backing up.")
    })
}

fn upsert_synced(db: &Db, sha256: &str, file_id: &str, size: i64) -> Result<(), AppError> {
    db.with_immediate(|tx| {
        tx.execute(
            "INSERT INTO cloud_synced_attachments (sha256, drive_file_id, size_bytes, synced_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(sha256) DO UPDATE SET drive_file_id = excluded.drive_file_id, size_bytes = excluded.size_bytes, synced_at = excluded.synced_at",
            params![sha256, file_id, size, now_iso()],
        )?;
        Ok(())
    })
}

fn safe_attachment_path(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    if !lexical_relative_ok(relative) {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    let path = root.join(relative);
    let canon = path.canonicalize()?;
    let root_canon = root.join("attachments").canonicalize()?;
    if !canon.starts_with(&root_canon) {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    Ok(canon)
}

fn lexical_relative_ok(relative: &str) -> bool {
    if relative.contains('\0') || relative.contains("..") {
        return false;
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return false;
    }
    let normalized = relative.replace('\\', "/");
    if normalized.len() >= 2 && normalized.as_bytes()[1] == b':' {
        return false;
    }
    normalized.starts_with("attachments/")
}

fn local_attachment_size(root: &Path, relative: &str) -> Option<i64> {
    safe_attachment_path(root, relative)
        .ok()
        .and_then(|path| std::fs::metadata(path).ok())
        .map(|meta| meta.len() as i64)
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn remove_if_exists(path: &Path) -> Result<(), AppError> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err.into()),
    }
}

fn err_message(err: &AppError) -> String {
    err.to_string()
}
