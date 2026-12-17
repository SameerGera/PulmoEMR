use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;

use crate::commands::formulary::{bounded, parse_formulation};
use crate::db::now_iso;
use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RxGroupSummary {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaperStep {
    pub step_order: i64,
    pub dose_text: String,
    pub duration_days: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RxGroupItem {
    pub id: String,
    pub formulary_id: Option<String>,
    pub brand_name: String,
    pub generic_salt: String,
    pub formulation: String,
    pub strength: String,
    pub is_tapered: bool,
    pub dosage_pattern: String,
    pub timing: String,
    pub device_instruction: String,
    pub duration_days: Option<i64>,
    pub taper_steps: Vec<TaperStep>,
    pub sort_order: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RxGroup {
    pub id: String,
    pub name: String,
    pub category: String,
    pub description: String,
    pub items: Vec<RxGroupItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RxGroupItemInput {
    pub formulary_id: Option<String>,
    pub brand_name: String,
    pub generic_salt: String,
    pub formulation: String,
    pub strength: String,
    pub is_tapered: bool,
    pub dosage_pattern: String,
    pub timing: String,
    pub device_instruction: String,
    pub duration_days: Option<i64>,
    pub taper_steps: Vec<TaperStep>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveRxGroup {
    pub id: Option<String>,
    pub name: String,
    pub category: String,
    pub description: String,
    pub items: Vec<RxGroupItemInput>,
}

#[tauri::command]
pub fn list_rx_groups(db: State<Db>, query: String) -> Result<Vec<RxGroupSummary>, AppError> {
    let trimmed = query.trim().to_string();
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, name, category, description
             FROM rx_groups
             WHERE ?1 = '' OR name COLLATE NOCASE LIKE ?1 ESCAPE '\\'
             ORDER BY name COLLATE NOCASE",
        )?;
        let pattern = if trimmed.is_empty() {
            String::new()
        } else {
            format!("%{}%", escape_like(&trimmed))
        };
        let rows = stmt.query_map(params![pattern], |row| {
            Ok(RxGroupSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                category: row.get(2)?,
                description: row.get(3)?,
            })
        })?;
        let mut groups = Vec::new();
        for row in rows {
            groups.push(row?);
        }
        Ok(groups)
    })
}

#[tauri::command]
pub fn get_rx_group(db: State<Db>, id: String) -> Result<RxGroup, AppError> {
    let id = require_id(id)?;
    db.with_conn(|conn| load_group(conn, &id))
}

#[tauri::command]
pub fn save_rx_group(db: State<Db>, input: SaveRxGroup) -> Result<RxGroup, AppError> {
    let name = bounded("Group name", &input.name, 1, 120)?;
    let category = {
        let trimmed = input.category.trim();
        if trimmed.is_empty() {
            "General".to_string()
        } else {
            bounded("Category", trimmed, 1, 40)?
        }
    };
    let description = bounded("Description", &input.description, 0, 500)?;
    let items = clean_items(&input.items)?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let id = match input.id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
            Some(existing) => {
                let changed = tx.execute(
                    "UPDATE rx_groups SET name = ?1, category = ?2, description = ?3 WHERE id = ?4",
                    params![name, category, description, existing],
                );
                match changed {
                    Ok(0) => return Err(AppError::not_found("Rx group not found")),
                    Ok(_) => existing.to_string(),
                    Err(err) => return Err(map_unique(err)),
                }
            }
            None => {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO rx_groups (id, name, category, description, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, name, category, description, now],
                )
                .map_err(map_unique)?;
                id
            }
        };
        tx.execute("DELETE FROM rx_group_items WHERE rx_group_id = ?1", params![id])?;
        for (index, item) in items.iter().enumerate() {
            if let Some(formulary_id) = &item.formulary_id {
                let found: Option<i64> = tx
                    .query_row("SELECT 1 FROM formulary_drugs WHERE id = ?1", [formulary_id], |row| row.get(0))
                    .optional()?;
                if found.is_none() {
                    return Err(AppError::validation("A group item points at a missing drug"));
                }
            }
            let taper_json = if item.taper_steps.is_empty() {
                None
            } else {
                Some(serde_json::to_string(&item.taper_steps).map_err(|err| AppError::validation(err.to_string()))?)
            };
            tx.execute(
                "INSERT INTO rx_group_items (
                    id, rx_group_id, formulary_id, brand_name, generic_salt, formulation, strength,
                    is_tapered, dosage_pattern, timing, device_instruction, duration_days, taper_steps_json, sort_order
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    Uuid::new_v4().to_string(),
                    id,
                    item.formulary_id,
                    item.brand_name,
                    item.generic_salt,
                    item.formulation,
                    item.strength,
                    if item.taper_steps.is_empty() { 0 } else { 1 },
                    item.dosage_pattern,
                    item.timing,
                    item.device_instruction,
                    item.duration_days,
                    taper_json,
                    index as i64,
                ],
            )?;
        }
        load_group(tx, &id)
    })
}

#[tauri::command]
pub fn delete_rx_group(db: State<Db>, id: String) -> Result<(), AppError> {
    let id = require_id(id)?;
    db.with_immediate(|tx| {
        let changed = tx.execute("DELETE FROM rx_groups WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(AppError::not_found("Rx group not found"));
        }
        Ok(())
    })
}

struct CleanItem {
    formulary_id: Option<String>,
    brand_name: String,
    generic_salt: String,
    formulation: String,
    strength: String,
    dosage_pattern: String,
    timing: String,
    device_instruction: String,
    duration_days: Option<i64>,
    taper_steps: Vec<TaperStep>,
}

fn clean_items(items: &[RxGroupItemInput]) -> Result<Vec<CleanItem>, AppError> {
    let mut clean = Vec::with_capacity(items.len());
    for item in items {
        let tapered = !item.taper_steps.is_empty();
        if item.is_tapered != tapered {
            return Err(AppError::validation("Taper flag must match the taper steps"));
        }
        if let Some(days) = item.duration_days {
            if !(1..=3650).contains(&days) {
                return Err(AppError::validation("Duration must be between 1 and 3650 days"));
            }
        }
        let mut steps = Vec::new();
        for (index, step) in item.taper_steps.iter().enumerate() {
            let dose_text = bounded("Taper dose", &step.dose_text, 1, 80)?;
            if !(1..=3650).contains(&step.duration_days) {
                return Err(AppError::validation("Each taper step needs a duration of 1 to 3650 days"));
            }
            steps.push(TaperStep {
                step_order: (index as i64) + 1,
                dose_text,
                duration_days: step.duration_days,
            });
        }
        let formulary_id = item
            .formulary_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        clean.push(CleanItem {
            formulary_id,
            brand_name: bounded("Brand", &item.brand_name, 1, 120)?,
            generic_salt: bounded("Generic salt", &item.generic_salt, 1, 160)?,
            formulation: parse_formulation(item.formulation.trim())?.to_string(),
            strength: bounded("Strength", &item.strength, 0, 40)?,
            dosage_pattern: bounded("Dosage", &item.dosage_pattern, 0, 80)?,
            timing: bounded("Timing", &item.timing, 0, 80)?,
            device_instruction: bounded("Device instruction", &item.device_instruction, 0, 400)?,
            duration_days: item.duration_days,
            taper_steps: steps,
        });
    }
    Ok(clean)
}

fn load_group(conn: &rusqlite::Connection, id: &str) -> Result<RxGroup, AppError> {
    let summary = conn
        .query_row(
            "SELECT id, name, category, description FROM rx_groups WHERE id = ?1",
            [id],
            |row| {
                Ok(RxGroupSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    category: row.get(2)?,
                    description: row.get(3)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::not_found("Rx group not found"))?;
    let mut stmt = conn.prepare(
        "SELECT id, formulary_id, brand_name, generic_salt, formulation, strength, is_tapered,
                dosage_pattern, timing, device_instruction, duration_days, taper_steps_json, sort_order
         FROM rx_group_items
         WHERE rx_group_id = ?1
         ORDER BY sort_order, rowid",
    )?;
    let rows = stmt.query_map(params![id], map_item)?;
    let mut items = Vec::new();
    for row in rows {
        items.push(row?);
    }
    Ok(RxGroup {
        id: summary.id,
        name: summary.name,
        category: summary.category,
        description: summary.description,
        items,
    })
}

fn map_item(row: &rusqlite::Row<'_>) -> rusqlite::Result<RxGroupItem> {
    let tapered: i64 = row.get(6)?;
    let taper_json: Option<String> = row.get(11)?;
    let taper_steps = match taper_json {
        Some(raw) => serde_json::from_str::<Vec<TaperStep>>(&raw).map_err(|err| {
            rusqlite::Error::FromSqlConversionFailure(11, rusqlite::types::Type::Text, Box::new(err))
        })?,
        None => Vec::new(),
    };
    Ok(RxGroupItem {
        id: row.get(0)?,
        formulary_id: row.get(1)?,
        brand_name: row.get(2)?,
        generic_salt: row.get(3)?,
        formulation: row.get(4)?,
        strength: row.get(5)?,
        is_tapered: tapered != 0,
        dosage_pattern: row.get(7)?,
        timing: row.get(8)?,
        device_instruction: row.get(9)?,
        duration_days: row.get(10)?,
        taper_steps,
        sort_order: row.get(12)?,
    })
}

fn map_unique(err: rusqlite::Error) -> AppError {
    match &err {
        rusqlite::Error::SqliteFailure(code, _)
            if code.code == rusqlite::ErrorCode::ConstraintViolation =>
        {
            AppError::validation("An Rx group with that name already exists")
        }
        _ => err.into(),
    }
}

fn require_id(id: String) -> Result<String, AppError> {
    let trimmed = id.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation("Id is required"));
    }
    Ok(trimmed)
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
