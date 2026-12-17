use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::db::now_iso;
use crate::error::AppError;
use crate::paths;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub visit_id: String,
    pub patient_id: String,
    pub category: String,
    pub original_filename: String,
    pub relative_path: String,
    pub absolute_path: String,
    pub mime_type: String,
    pub sha256: String,
    pub created_at: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentBytes {
    pub mime_type: String,
    pub data_base64: String,
}

#[tauri::command]
pub async fn import_attachment(
    app: AppHandle,
    db: State<'_, Db>,
    visit_id: String,
    category: String,
    source_path: String,
) -> Result<Attachment, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let category = parse_category(&category)?.to_string();
    let source = PathBuf::from(source_path.trim());
    if !source.is_file() {
        return Err(AppError::validation("Choose a file to import"));
    }
    let patient_id = db.with_conn(|conn| {
        conn.query_row("SELECT patient_id FROM visits WHERE id = ?1", [&visit_id], |row| row.get::<_, String>(0))
            .optional()?
            .ok_or_else(|| AppError::not_found("Visit not found"))
    })?;
    let root = paths::clinic_root(&app)?;
    let folder = root.join("attachments").join(&patient_id).join(&visit_id);
    let original = sanitize_filename(
        source
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file"),
    );
    let id = Uuid::new_v4().to_string();
    let disk_name = fit_disk_name(&folder, &id, &original)?;
    let dest = folder.join(&disk_name);
    let relative = format!("attachments/{patient_id}/{visit_id}/{disk_name}");
    let copied = tauri::async_runtime::spawn_blocking(move || store_copy(source, dest))
        .await
        .map_err(|err| AppError::io(err.to_string()))??;
    let now = now_iso();
    let inserted = db.with_immediate(|tx| {
        tx.execute(
            "INSERT INTO visit_attachments (
                id, visit_id, patient_id, category, original_filename, relative_path, mime_type, sha256, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![id, visit_id, patient_id, category, original, relative, copied.0, copied.1, now],
        )?;
        load_attachment(tx, &id, &root)
    });
    if let Err(err) = &inserted {
        let _ = std::fs::remove_file(root.join("attachments").join(&patient_id).join(&visit_id).join(&disk_name));
        return Err(err.clone_error());
    }
    inserted
}

#[tauri::command]
pub fn list_attachments(app: AppHandle, db: State<Db>, patient_id: String) -> Result<Vec<Attachment>, AppError> {
    let patient_id = require_id(patient_id, "Patient id")?;
    let root = paths::clinic_root(&app)?;
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, visit_id, patient_id, category, original_filename, relative_path, mime_type, sha256, created_at
             FROM visit_attachments WHERE patient_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([&patient_id], |row| map_row(row, &root))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    })
}

#[tauri::command]
pub fn list_attachments_for_visit(app: AppHandle, db: State<Db>, visit_id: String) -> Result<Vec<Attachment>, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let root = paths::clinic_root(&app)?;
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, visit_id, patient_id, category, original_filename, relative_path, mime_type, sha256, created_at
             FROM visit_attachments WHERE visit_id = ?1 ORDER BY created_at DESC, rowid DESC",
        )?;
        let rows = stmt.query_map([&visit_id], |row| map_row(row, &root))?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    })
}

#[tauri::command]
pub fn delete_attachment(app: AppHandle, db: State<Db>, id: String) -> Result<(), AppError> {
    let id = require_id(id, "Attachment id")?;
    let root = paths::clinic_root(&app)?;
    let relative = db.with_conn(|conn| {
        conn.query_row(
            "SELECT relative_path FROM visit_attachments WHERE id = ?1",
            [&id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("Attachment not found"))
    })?;
    let absolute = resolve_relative(&root, &relative)?;
    if absolute.exists() {
        std::fs::remove_file(&absolute)?;
    }
    db.with_immediate(|tx| {
        tx.execute("DELETE FROM visit_attachments WHERE id = ?1", [&id])?;
        Ok(())
    })
}

#[tauri::command]
pub fn read_attachment_bytes(app: AppHandle, db: State<Db>, id: String) -> Result<AttachmentBytes, AppError> {
    let id = require_id(id, "Attachment id")?;
    let root = paths::clinic_root(&app)?;
    let (relative, mime) = db.with_conn(|conn| {
        conn.query_row(
            "SELECT relative_path, mime_type FROM visit_attachments WHERE id = ?1",
            [&id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("Attachment not found"))
    })?;
    if mime != "application/pdf" {
        return Err(AppError::validation("Only PDF attachments are loaded as bytes"));
    }
    let absolute = resolve_relative(&root, &relative)?;
    let bytes = std::fs::read(&absolute)?;
    Ok(AttachmentBytes {
        mime_type: mime,
        data_base64: base64_encode(&bytes),
    })
}

fn store_copy(source: PathBuf, dest: PathBuf) -> Result<(String, String), AppError> {
    let bytes = std::fs::read(&source)?;
    if bytes.is_empty() {
        return Err(AppError::validation("The file is empty"));
    }
    let mime = sniff(&bytes, &source)?;
    let sha = format!("{:x}", Sha256::digest(&bytes));
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&dest, &bytes)?;
    Ok((mime, sha))
}

fn sniff(bytes: &[u8], source: &Path) -> Result<String, AppError> {
    let ext = source.extension().and_then(|value| value.to_str()).unwrap_or("").to_ascii_lowercase();
    let mime = match ext.as_str() {
        "jpg" | "jpeg" if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) => "image/jpeg",
        "png" if bytes.starts_with(&[0x89, b'P', b'N', b'G']) => "image/png",
        "webp" if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" => "image/webp",
        "pdf" if bytes.starts_with(b"%PDF") => "application/pdf",
        _ => return Err(AppError::validation("File must be a JPEG, PNG, WebP, or PDF")),
    };
    Ok(mime.to_string())
}

fn sanitize_filename(name: &str) -> String {
    let mut cleaned = String::new();
    for ch in name.chars() {
        if ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            cleaned.push('_');
        } else {
            cleaned.push(ch);
        }
    }
    let trimmed = cleaned.trim_end_matches([' ', '.']).trim_start().to_string();
    if trimmed.is_empty() { "file".to_string() } else { trimmed }
}

fn fit_disk_name(folder: &Path, id: &str, original: &str) -> Result<String, AppError> {
    let extension = Path::new(original)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_string();
    let stem = Path::new(original)
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("file");
    let mut stem_owned = stem.to_string();
    loop {
        let name = if extension.is_empty() {
            format!("{id}_{stem_owned}")
        } else {
            format!("{id}_{stem_owned}.{extension}")
        };
        let full = folder.join(&name);
        if full.to_string_lossy().chars().count() <= 259 {
            return Ok(name);
        }
        if stem_owned.chars().count() <= 4 {
            return Err(AppError::validation("Attachment path exceeds MAX_PATH"));
        }
        stem_owned.pop();
    }
}

fn parse_category(value: &str) -> Result<&str, AppError> {
    match value.trim() {
        "CXR" | "HRCT" | "PFT" | "LAB" | "OTHER" => Ok(value.trim()),
        _ => Err(AppError::validation("Category must be CXR, HRCT, PFT, LAB, or OTHER")),
    }
}

fn require_id(id: String, label: &str) -> Result<String, AppError> {
    let trimmed = id.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation(format!("{label} is required")));
    }
    Ok(trimmed)
}

fn resolve_relative(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    if !relative.starts_with("attachments/") || relative.contains("..") {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    let mut path = root.to_path_buf();
    for part in relative.split(['/', '\\']) {
        if part.is_empty() || part == "." || part == ".." {
            return Err(AppError::validation("Attachment path is outside the clinic folder"));
        }
        path.push(part);
    }
    Ok(path)
}

fn load_attachment(conn: &rusqlite::Connection, id: &str, root: &Path) -> Result<Attachment, AppError> {
    conn.query_row(
        "SELECT id, visit_id, patient_id, category, original_filename, relative_path, mime_type, sha256, created_at
         FROM visit_attachments WHERE id = ?1",
        [id],
        |row| map_row(row, root),
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Attachment not found"))
}

fn map_row(row: &rusqlite::Row<'_>, root: &Path) -> rusqlite::Result<Attachment> {
    let relative: String = row.get(5)?;
    let absolute = resolve_relative(root, &relative).map_err(|err| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(err.to_string())))
    })?;
    Ok(Attachment {
        id: row.get(0)?,
        visit_id: row.get(1)?,
        patient_id: row.get(2)?,
        category: row.get(3)?,
        original_filename: row.get(4)?,
        relative_path: relative,
        absolute_path: absolute.to_string_lossy().to_string(),
        mime_type: row.get(6)?,
        sha256: row.get(7)?,
        created_at: row.get(8)?,
    })
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    let mut index = 0;
    while index + 3 <= data.len() {
        let chunk = ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8) | data[index + 2] as u32;
        out.push(TABLE[((chunk >> 18) & 63) as usize] as char);
        out.push(TABLE[((chunk >> 12) & 63) as usize] as char);
        out.push(TABLE[((chunk >> 6) & 63) as usize] as char);
        out.push(TABLE[(chunk & 63) as usize] as char);
        index += 3;
    }
    let rest = data.len() - index;
    if rest == 1 {
        let chunk = (data[index] as u32) << 16;
        out.push(TABLE[((chunk >> 18) & 63) as usize] as char);
        out.push(TABLE[((chunk >> 12) & 63) as usize] as char);
        out.push('=');
        out.push('=');
    } else if rest == 2 {
        let chunk = ((data[index] as u32) << 16) | ((data[index + 1] as u32) << 8);
        out.push(TABLE[((chunk >> 18) & 63) as usize] as char);
        out.push(TABLE[((chunk >> 12) & 63) as usize] as char);
        out.push(TABLE[((chunk >> 6) & 63) as usize] as char);
        out.push('=');
    }
    out
}

trait CloneError {
    fn clone_error(&self) -> AppError;
}

impl CloneError for AppError {
    fn clone_error(&self) -> AppError {
        match self {
            AppError::Db { message } => AppError::db(message.clone()),
            AppError::Validation { message } => AppError::validation(message.clone()),
            AppError::NotFound { message } => AppError::not_found(message.clone()),
            AppError::VisitFinalized { message } => AppError::visit_finalized(message.clone()),
            AppError::Io { message } => AppError::io(message.clone()),
        }
    }
}
