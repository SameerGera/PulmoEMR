use std::path::{Path, PathBuf};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::db::now_iso;
use crate::error::AppError;
use crate::paths;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientSummary {
    pub id: String,
    pub uhid: String,
    pub full_name: String,
    pub phone: Option<String>,
    pub sex: String,
    pub dob: Option<String>,
    pub age_years: Option<i64>,
    pub archived_at: Option<String>,
    pub finalized_visit_count: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Patient {
    pub id: String,
    pub uhid: String,
    pub full_name: String,
    pub phone: Option<String>,
    pub sex: String,
    pub dob: Option<String>,
    pub age_years: Option<i64>,
    pub address: Option<String>,
    pub allergies_text: String,
    pub chronic_conditions_text: String,
    pub smoking_status: String,
    pub smoking_pack_years: Option<f64>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientInput {
    pub full_name: String,
    pub phone: Option<String>,
    pub sex: String,
    pub dob: Option<String>,
    pub age_years: Option<i64>,
    pub address: Option<String>,
    #[serde(default)]
    pub allergies_text: String,
    #[serde(default)]
    pub chronic_conditions_text: String,
    #[serde(default = "default_smoking")]
    pub smoking_status: String,
    pub smoking_pack_years: Option<f64>,
}

fn default_smoking() -> String {
    "unknown".to_string()
}

struct CleanPatient {
    full_name: String,
    phone: Option<String>,
    sex: String,
    dob: Option<String>,
    age_years: Option<i64>,
    address: Option<String>,
    allergies_text: String,
    chronic_conditions_text: String,
    smoking_status: String,
    smoking_pack_years: Option<f64>,
}

#[tauri::command]
pub fn search_patients(
    db: State<Db>,
    query: String,
    limit: u32,
    include_archived: Option<bool>,
) -> Result<Vec<PatientSummary>, AppError> {
    let trimmed = query.trim();
    let include_archived = if include_archived.unwrap_or(false) { 1 } else { 0 };
    db.with_conn(|conn| {
        if trimmed.is_empty() {
            let mut stmt = conn.prepare(
                "SELECT id, uhid, full_name, phone, sex, dob, age_years, archived_at,
                        (SELECT COUNT(*) FROM visits WHERE visits.patient_id = patients.id AND status = 'finalized')
                 FROM patients
                 WHERE (?1 = 1 OR archived_at IS NULL)
                 ORDER BY updated_at DESC
                 LIMIT 50",
            )?;
            let rows = stmt.query_map([include_archived], map_summary)?;
            return collect_summaries(rows);
        }
        let pattern = format!("%{}%", escape_like(trimmed));
        let digits = phone_digits(trimmed);
        let digit_pattern = if digits.len() >= 10 {
            format!("%{}%", &digits[digits.len() - 10..])
        } else if digits.is_empty() {
            String::new()
        } else {
            format!("%{}%", digits)
        };
        let capped = i64::from(limit.clamp(1, 100));
        let mut stmt = conn.prepare(
            "SELECT id, uhid, full_name, phone, sex, dob, age_years, archived_at,
                    (SELECT COUNT(*) FROM visits WHERE visits.patient_id = patients.id AND status = 'finalized')
             FROM patients
             WHERE (?3 = 1 OR archived_at IS NULL)
               AND (full_name COLLATE NOCASE LIKE ?1 ESCAPE '\\'
                OR IFNULL(phone, '') LIKE ?1 ESCAPE '\\'
                OR uhid COLLATE NOCASE LIKE ?1 ESCAPE '\\'
                OR (?4 != '' AND REPLACE(REPLACE(REPLACE(REPLACE(REPLACE(IFNULL(phone, ''), ' ', ''), '-', ''), '+', ''), '(', ''), ')', '') LIKE ?4 ESCAPE '\\'))
             ORDER BY updated_at DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![pattern, capped, include_archived, digit_pattern], map_summary)?;
        collect_summaries(rows)
    })
}

#[tauri::command]
pub fn archive_patient(db: State<Db>, patient_id: String, archived: bool) -> Result<(), AppError> {
    let patient_id = require_patient_id(patient_id)?;
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE patients SET archived_at = ?1, updated_at = ?2 WHERE id = ?3",
            params![if archived { Some(now_iso()) } else { None }, now_iso(), patient_id],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("patient not found"));
        }
        Ok(())
    })
}

#[tauri::command]
pub fn delete_patient(app: AppHandle, db: State<Db>, patient_id: String) -> Result<(), AppError> {
    let patient_id = require_patient_id(patient_id)?;
    let root = paths::clinic_root(&app)?;
    let paths_to_remove = db.with_immediate(|tx| {
        let exists: Option<String> = tx
            .query_row("SELECT id FROM patients WHERE id = ?1", [&patient_id], |row| row.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::not_found("patient not found"));
        }
        let finalized: i64 = tx.query_row(
            "SELECT COUNT(*) FROM visits WHERE patient_id = ?1 AND status = 'finalized'",
            [&patient_id],
            |row| row.get(0),
        )?;
        if finalized > 0 {
            return Err(AppError::validation(
                "Cannot permanently delete a patient with finalized visits. Archive them instead.",
            ));
        }
        let mut stmt = tx.prepare("SELECT relative_path FROM visit_attachments WHERE patient_id = ?1")?;
        let rows = stmt.query_map([&patient_id], |row| row.get::<_, String>(0))?;
        let mut relative_paths = Vec::new();
        for row in rows {
            relative_paths.push(row?);
        }
        drop(stmt);
        tx.execute(
            "DELETE FROM visit_addenda WHERE visit_id IN (SELECT id FROM visits WHERE patient_id = ?1)",
            [&patient_id],
        )?;
        tx.execute("DELETE FROM visits WHERE patient_id = ?1", [&patient_id])?;
        tx.execute("DELETE FROM visit_attachments WHERE patient_id = ?1", [&patient_id])?;
        tx.execute("DELETE FROM patients WHERE id = ?1", [&patient_id])?;
        Ok(relative_paths)
    })?;
    for relative in paths_to_remove {
        if let Ok(path) = safe_attachment_path(&root, &relative) {
            let _ = std::fs::remove_file(path);
        }
    }
    Ok(())
}

#[tauri::command]
pub fn get_patient(db: State<Db>, id: String) -> Result<Patient, AppError> {
    let id = id.trim().to_string();
    if id.is_empty() {
        return Err(AppError::validation("Patient id is required"));
    }
    db.with_conn(|conn| load_patient(conn, &id))
}

#[tauri::command]
pub fn create_patient(db: State<Db>, input: PatientInput) -> Result<Patient, AppError> {
    let clean = clean_patient(input)?;
    db.with_immediate(|tx| {
        let max_seq: Option<i64> = tx.query_row(
            "SELECT MAX(CAST(substr(uhid, 5) AS INTEGER))
             FROM patients
             WHERE uhid GLOB 'EMR-[0-9]*'
               AND substr(uhid, 5) NOT GLOB '*[^0-9]*'",
            [],
            |row| row.get(0),
        )?;
        let next = max_seq
            .unwrap_or(0)
            .checked_add(1)
            .ok_or_else(|| AppError::validation("UHID sequence is exhausted"))?;
        let uhid = format!("EMR-{next:05}");
        let id = Uuid::new_v4().to_string();
        let now = now_iso();
        tx.execute(
            "INSERT INTO patients (
                id, uhid, full_name, phone, sex, dob, age_years, address,
                allergies_text, chronic_conditions_text, smoking_status, smoking_pack_years,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                id,
                uhid,
                clean.full_name,
                clean.phone,
                clean.sex,
                clean.dob,
                clean.age_years,
                clean.address,
                clean.allergies_text,
                clean.chronic_conditions_text,
                clean.smoking_status,
                clean.smoking_pack_years,
                now,
                now,
            ],
        )?;
        load_patient(tx, &id)
    })
}

#[tauri::command]
pub fn update_patient(db: State<Db>, id: String, input: PatientInput) -> Result<Patient, AppError> {
    let id = id.trim().to_string();
    if id.is_empty() {
        return Err(AppError::validation("Patient id is required"));
    }
    let clean = clean_patient(input)?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE patients
             SET full_name = ?1,
                 phone = ?2,
                 sex = ?3,
                 dob = ?4,
                 age_years = ?5,
                 address = ?6,
                 allergies_text = ?7,
                 chronic_conditions_text = ?8,
                 smoking_status = ?9,
                 smoking_pack_years = ?10,
                 updated_at = ?11
             WHERE id = ?12",
            params![
                clean.full_name,
                clean.phone,
                clean.sex,
                clean.dob,
                clean.age_years,
                clean.address,
                clean.allergies_text,
                clean.chronic_conditions_text,
                clean.smoking_status,
                clean.smoking_pack_years,
                now,
                id,
            ],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("patient not found"));
        }
        load_patient(tx, &id)
    })
}

fn clean_patient(input: PatientInput) -> Result<CleanPatient, AppError> {
    let full_name = input.full_name.trim();
    let name_len = full_name.chars().count();
    if name_len == 0 {
        return Err(AppError::validation("Name is required"));
    }
    if name_len > 200 {
        return Err(AppError::validation("Name must be 200 characters or fewer"));
    }
    let sex = match input.sex.trim() {
        "M" | "F" | "O" => input.sex.trim().to_string(),
        _ => return Err(AppError::validation("Sex must be M, F, or O")),
    };
    let smoking_status = match input.smoking_status.trim() {
        "never" | "former" | "current" | "unknown" => input.smoking_status.trim().to_string(),
        _ => {
            return Err(AppError::validation(
                "Smoking status must be never, former, current, or unknown",
            ))
        }
    };
    if let Some(age) = input.age_years {
        if !(1..=120).contains(&age) {
            return Err(AppError::validation("Age must be between 1 and 120."));
        }
    }
    let smoking_pack_years = if smoking_status == "never" {
        None
    } else {
        input.smoking_pack_years
    };
    if let Some(pack_years) = smoking_pack_years {
        if !pack_years.is_finite() || !(0.0..=300.0).contains(&pack_years) {
            return Err(AppError::validation("Pack-years must be between 0 and 300"));
        }
    }
    Ok(CleanPatient {
        full_name: full_name.to_string(),
        phone: blank_to_none(input.phone),
        sex,
        dob: clean_dob(input.dob)?,
        age_years: input.age_years,
        address: blank_to_none(input.address),
        allergies_text: input.allergies_text.trim().to_string(),
        chronic_conditions_text: input.chronic_conditions_text.trim().to_string(),
        smoking_status,
        smoking_pack_years,
    })
}

fn clean_dob(value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(raw) = value else {
        return Ok(None);
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map_err(|_| AppError::validation("Date of birth must be YYYY-MM-DD"))?;
    Ok(Some(trimmed.to_string()))
}

fn blank_to_none(value: Option<String>) -> Option<String> {
    value.and_then(|raw| {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}

fn phone_digits(value: &str) -> String {
    value.chars().filter(|ch| ch.is_ascii_digit()).collect()
}

fn escape_like(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        if ch == '\\' || ch == '%' || ch == '_' {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn collect_summaries(
    rows: rusqlite::MappedRows<'_, impl FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<PatientSummary>>,
) -> Result<Vec<PatientSummary>, AppError> {
    let mut patients = Vec::new();
    for row in rows {
        patients.push(row?);
    }
    Ok(patients)
}

fn load_patient(conn: &rusqlite::Connection, id: &str) -> Result<Patient, AppError> {
    conn.query_row(
        "SELECT id, uhid, full_name, phone, sex, dob, age_years, address,
                allergies_text, chronic_conditions_text, smoking_status, smoking_pack_years,
                created_at, updated_at
         FROM patients
         WHERE id = ?1",
        [id],
        map_patient,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("patient not found"))
}

fn map_summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<PatientSummary> {
    Ok(PatientSummary {
        id: row.get(0)?,
        uhid: row.get(1)?,
        full_name: row.get(2)?,
        phone: row.get(3)?,
        sex: row.get(4)?,
        dob: row.get(5)?,
        age_years: row.get(6)?,
        archived_at: row.get(7)?,
        finalized_visit_count: row.get(8)?,
    })
}

fn require_patient_id(patient_id: String) -> Result<String, AppError> {
    let trimmed = patient_id.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation("Patient id is required"));
    }
    Ok(trimmed)
}

fn safe_attachment_path(root: &Path, relative: &str) -> Result<PathBuf, AppError> {
    if relative.contains('\0') || relative.contains("..") {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    let normalized = relative.replace('\\', "/");
    if !normalized.starts_with("attachments/") || Path::new(relative).is_absolute() {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    let path = root.join(relative);
    if !path.exists() {
        return Ok(path);
    }
    let canon = path.canonicalize()?;
    let root_canon = root.join("attachments").canonicalize()?;
    if !canon.starts_with(&root_canon) {
        return Err(AppError::validation("Attachment path is outside the clinic folder"));
    }
    Ok(canon)
}

fn map_patient(row: &rusqlite::Row<'_>) -> rusqlite::Result<Patient> {
    Ok(Patient {
        id: row.get(0)?,
        uhid: row.get(1)?,
        full_name: row.get(2)?,
        phone: row.get(3)?,
        sex: row.get(4)?,
        dob: row.get(5)?,
        age_years: row.get(6)?,
        address: row.get(7)?,
        allergies_text: row.get(8)?,
        chronic_conditions_text: row.get(9)?,
        smoking_status: row.get(10)?,
        smoking_pack_years: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}
