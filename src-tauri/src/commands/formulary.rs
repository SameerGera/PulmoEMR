use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::db::now_iso;
use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormularyDrug {
    pub id: String,
    pub brand_name: String,
    pub generic_salt: String,
    pub formulation: String,
    pub strength: String,
    pub default_dosage: String,
    pub default_timing: String,
    pub default_duration_days: Option<i64>,
    pub default_device_instruction: String,
    pub is_favorite: bool,
    pub usage_count: i64,
    pub is_active: bool,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FormularyInput {
    pub brand_name: String,
    pub generic_salt: String,
    pub formulation: String,
    pub strength: String,
    pub default_dosage: String,
    pub default_timing: String,
    pub default_duration_days: Option<i64>,
    pub default_device_instruction: String,
    pub is_favorite: bool,
}

struct CleanDrug {
    brand_name: String,
    generic_salt: String,
    formulation: String,
    strength: String,
    default_dosage: String,
    default_timing: String,
    default_duration_days: Option<i64>,
    default_device_instruction: String,
    is_favorite: bool,
}

#[tauri::command]
pub fn list_formulary(
    db: State<Db>,
    query: String,
    favorites_only: bool,
    include_inactive: bool,
    limit: u32,
) -> Result<Vec<FormularyDrug>, AppError> {
    let trimmed = query.trim();
    let pattern = if trimmed.is_empty() {
        String::new()
    } else {
        format!("%{}%", escape_like(trimmed))
    };
    let capped = i64::from(limit.clamp(1, 500));
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, brand_name, generic_salt, formulation, strength, default_dosage, default_timing,
                    default_duration_days, default_device_instruction, is_favorite, usage_count, is_active, created_at
             FROM formulary_drugs
             WHERE (?1 = 1 OR is_active = 1)
               AND (?2 = 0 OR is_favorite = 1)
               AND (
                    ?3 = ''
                    OR brand_name COLLATE NOCASE LIKE ?3 ESCAPE '\\'
                    OR generic_salt COLLATE NOCASE LIKE ?3 ESCAPE '\\'
               )
             ORDER BY is_favorite DESC, usage_count DESC, brand_name COLLATE NOCASE
             LIMIT ?4",
        )?;
        let rows = stmt.query_map(
            params![
                if include_inactive { 1 } else { 0 },
                if favorites_only { 1 } else { 0 },
                pattern,
                capped,
            ],
            map_drug,
        )?;
        let mut drugs = Vec::new();
        for row in rows {
            drugs.push(row?);
        }
        Ok(drugs)
    })
}

#[tauri::command]
pub fn get_formulary_drug(db: State<Db>, id: String) -> Result<FormularyDrug, AppError> {
    let id = require_id(id)?;
    db.with_conn(|conn| load_drug(conn, &id))
}

#[tauri::command]
pub fn create_formulary_drug(db: State<Db>, input: FormularyInput) -> Result<FormularyDrug, AppError> {
    let clean = clean_drug(input)?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    db.with_immediate(|tx| {
        tx.execute(
            "INSERT INTO formulary_drugs (
                id, brand_name, generic_salt, formulation, strength, default_dosage, default_timing,
                default_duration_days, default_device_instruction, is_favorite, usage_count, is_active, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0, 1, ?11)",
            params![
                id,
                clean.brand_name,
                clean.generic_salt,
                clean.formulation,
                clean.strength,
                clean.default_dosage,
                clean.default_timing,
                clean.default_duration_days,
                clean.default_device_instruction,
                if clean.is_favorite { 1 } else { 0 },
                now,
            ],
        )?;
        load_drug(tx, &id)
    })
}

#[tauri::command]
pub fn update_formulary_drug(
    db: State<Db>,
    id: String,
    input: FormularyInput,
) -> Result<FormularyDrug, AppError> {
    let id = require_id(id)?;
    let clean = clean_drug(input)?;
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE formulary_drugs
             SET brand_name = ?1,
                 generic_salt = ?2,
                 formulation = ?3,
                 strength = ?4,
                 default_dosage = ?5,
                 default_timing = ?6,
                 default_duration_days = ?7,
                 default_device_instruction = ?8,
                 is_favorite = ?9
             WHERE id = ?10",
            params![
                clean.brand_name,
                clean.generic_salt,
                clean.formulation,
                clean.strength,
                clean.default_dosage,
                clean.default_timing,
                clean.default_duration_days,
                clean.default_device_instruction,
                if clean.is_favorite { 1 } else { 0 },
                id,
            ],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("drug not found"));
        }
        load_drug(tx, &id)
    })
}

#[tauri::command]
pub fn set_formulary_active(db: State<Db>, id: String, is_active: bool) -> Result<FormularyDrug, AppError> {
    let id = require_id(id)?;
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE formulary_drugs SET is_active = ?1 WHERE id = ?2",
            params![if is_active { 1 } else { 0 }, id],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("drug not found"));
        }
        load_drug(tx, &id)
    })
}

#[tauri::command]
pub fn toggle_formulary_favorite(db: State<Db>, id: String) -> Result<FormularyDrug, AppError> {
    let id = require_id(id)?;
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE formulary_drugs SET is_favorite = CASE WHEN is_favorite = 1 THEN 0 ELSE 1 END WHERE id = ?1",
            params![id],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("drug not found"));
        }
        load_drug(tx, &id)
    })
}

fn clean_drug(input: FormularyInput) -> Result<CleanDrug, AppError> {
    let brand_name = bounded("Brand", &input.brand_name, 1, 120)?;
    let generic_salt = bounded("Generic salt", &input.generic_salt, 1, 160)?;
    let formulation = parse_formulation(input.formulation.trim())?.to_string();
    let strength = bounded("Strength", &input.strength, 0, 40)?;
    let default_dosage = bounded("Dosage", &input.default_dosage, 0, 80)?;
    let default_timing = bounded("Timing", &input.default_timing, 0, 80)?;
    let default_device_instruction = bounded("Device instruction", &input.default_device_instruction, 0, 400)?;
    if let Some(days) = input.default_duration_days {
        if !(1..=3650).contains(&days) {
            return Err(AppError::validation("Duration must be between 1 and 3650 days"));
        }
    }
    Ok(CleanDrug {
        brand_name,
        generic_salt,
        formulation,
        strength,
        default_dosage,
        default_timing,
        default_duration_days: input.default_duration_days,
        default_device_instruction,
        is_favorite: input.is_favorite,
    })
}

pub fn parse_formulation(value: &str) -> Result<&str, AppError> {
    match value {
        "TAB" | "CAP" | "SYP" | "MDI" | "DPI" | "RESPULE" | "INJ" | "DROPS" | "OINT" | "OTHER" => Ok(value),
        _ => Err(AppError::validation(
            "Formulation must be TAB, CAP, SYP, MDI, DPI, RESPULE, INJ, DROPS, OINT, or OTHER",
        )),
    }
}

pub fn bounded(label: &str, value: &str, min_chars: usize, max_chars: usize) -> Result<String, AppError> {
    let trimmed = value.trim();
    let len = trimmed.chars().count();
    if len < min_chars {
        return Err(AppError::validation(format!("{label} is required")));
    }
    if len > max_chars {
        return Err(AppError::validation(format!("{label} must be {max_chars} characters or fewer")));
    }
    Ok(trimmed.to_string())
}

fn require_id(id: String) -> Result<String, AppError> {
    let trimmed = id.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation("Id is required"));
    }
    Ok(trimmed)
}

fn load_drug(conn: &rusqlite::Connection, id: &str) -> Result<FormularyDrug, AppError> {
    conn.query_row(
        "SELECT id, brand_name, generic_salt, formulation, strength, default_dosage, default_timing,
                default_duration_days, default_device_instruction, is_favorite, usage_count, is_active, created_at
         FROM formulary_drugs WHERE id = ?1",
        [id],
        map_drug,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("drug not found"))
}

fn map_drug(row: &rusqlite::Row<'_>) -> rusqlite::Result<FormularyDrug> {
    let favorite: i64 = row.get(9)?;
    let active: i64 = row.get(11)?;
    Ok(FormularyDrug {
        id: row.get(0)?,
        brand_name: row.get(1)?,
        generic_salt: row.get(2)?,
        formulation: row.get(3)?,
        strength: row.get(4)?,
        default_dosage: row.get(5)?,
        default_timing: row.get(6)?,
        default_duration_days: row.get(7)?,
        default_device_instruction: row.get(8)?,
        is_favorite: favorite != 0,
        usage_count: row.get(10)?,
        is_active: active != 0,
        created_at: row.get(12)?,
    })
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
