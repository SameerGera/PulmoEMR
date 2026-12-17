use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::State;
use uuid::Uuid;

use crate::commands::formulary::bounded;
use crate::db::now_iso;
use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClinicalTemplate {
    pub id: String,
    pub template_type: String,
    pub title: String,
    pub payload: Value,
    pub usage_count: i64,
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveTemplate {
    pub id: Option<String>,
    pub template_type: String,
    pub title: String,
    pub payload: Value,
}

#[tauri::command]
pub fn list_templates(db: State<Db>, template_type: Option<String>) -> Result<Vec<ClinicalTemplate>, AppError> {
    let filter = match template_type.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => Some(parse_template_type(value)?.to_string()),
        None => None,
    };
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, template_type, title, payload_json, usage_count, created_at
             FROM clinical_templates
             WHERE ?1 = '' OR template_type = ?1
             ORDER BY template_type, title COLLATE NOCASE",
        )?;
        let rows = stmt.query_map(params![filter.unwrap_or_default()], map_template)?;
        let mut templates = Vec::new();
        for row in rows {
            templates.push(row?);
        }
        Ok(templates)
    })
}

#[tauri::command]
pub fn save_template(db: State<Db>, input: SaveTemplate) -> Result<ClinicalTemplate, AppError> {
    let template_type = parse_template_type(input.template_type.trim())?.to_string();
    let title = bounded("Title", &input.title, 1, 120)?;
    let payload = canonical_payload(&template_type, &input.payload)?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let id = match input.id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
            Some(existing) => {
                let changed = tx.execute(
                    "UPDATE clinical_templates SET template_type = ?1, title = ?2, payload_json = ?3 WHERE id = ?4",
                    params![template_type, title, payload, existing],
                )?;
                if changed == 0 {
                    return Err(AppError::not_found("template not found"));
                }
                existing.to_string()
            }
            None => {
                let id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO clinical_templates (id, template_type, title, payload_json, usage_count, created_at)
                     VALUES (?1, ?2, ?3, ?4, 0, ?5)",
                    params![id, template_type, title, payload, now],
                )?;
                id
            }
        };
        load_template(tx, &id)
    })
}

#[tauri::command]
pub fn delete_template(db: State<Db>, id: String) -> Result<(), AppError> {
    let id = id.trim().to_string();
    if id.is_empty() {
        return Err(AppError::validation("Id is required"));
    }
    db.with_immediate(|tx| {
        let changed = tx.execute("DELETE FROM clinical_templates WHERE id = ?1", params![id])?;
        if changed == 0 {
            return Err(AppError::not_found("template not found"));
        }
        Ok(())
    })
}

fn parse_template_type(value: &str) -> Result<&str, AppError> {
    match value {
        "diagnosis" | "advice" | "lab_panel" | "chief_complaint" => Ok(value),
        _ => Err(AppError::validation(
            "Template type must be diagnosis, advice, lab_panel, or chief_complaint",
        )),
    }
}

fn canonical_payload(template_type: &str, payload: &Value) -> Result<String, AppError> {
    let canonical = if template_type == "lab_panel" {
        let tests = payload
            .get("tests")
            .and_then(Value::as_array)
            .ok_or_else(|| AppError::validation("Lab panel needs a tests list"))?;
        let mut clean = Vec::new();
        for test in tests {
            let text = test
                .as_str()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| AppError::validation("Each lab test must be text"))?;
            if text.chars().count() > 120 {
                return Err(AppError::validation("A lab test must be 120 characters or fewer"));
            }
            clean.push(text.to_string());
        }
        if clean.is_empty() {
            return Err(AppError::validation("Lab panel needs at least one test"));
        }
        json!({ "tests": clean })
    } else {
        let text = payload
            .get("text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AppError::validation("Template text is required"))?;
        if text.chars().count() > 1000 {
            return Err(AppError::validation("Template text must be 1000 characters or fewer"));
        }
        json!({ "text": text })
    };
    serde_json::to_string(&canonical).map_err(|err| AppError::validation(err.to_string()))
}

fn load_template(conn: &rusqlite::Connection, id: &str) -> Result<ClinicalTemplate, AppError> {
    conn.query_row(
        "SELECT id, template_type, title, payload_json, usage_count, created_at FROM clinical_templates WHERE id = ?1",
        [id],
        map_template,
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("template not found"))
}

fn map_template(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClinicalTemplate> {
    let raw: String = row.get(3)?;
    let payload = serde_json::from_str(&raw).unwrap_or_else(|_| json!({}));
    Ok(ClinicalTemplate {
        id: row.get(0)?,
        template_type: row.get(1)?,
        title: row.get(2)?,
        payload,
        usage_count: row.get(4)?,
        created_at: row.get(5)?,
    })
}
