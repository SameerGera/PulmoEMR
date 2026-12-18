use rusqlite::{params, Transaction};
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

use crate::db::{now_iso, with_immediate};
use crate::error::AppError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedFile {
    drugs: Vec<SeedDrug>,
    groups: Vec<SeedGroup>,
    templates: Vec<SeedTemplate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedDrug {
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

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedGroup {
    name: String,
    category: String,
    items: Vec<SeedGroupItem>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedGroupItem {
    brand_name: String,
    generic_salt: String,
    formulation: String,
    strength: String,
    is_tapered: bool,
    dosage_pattern: String,
    timing: String,
    device_instruction: String,
    duration_days: Option<i64>,
    taper_steps: Vec<SeedTaperStep>,
}

#[derive(Debug, Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct SeedTaperStep {
    step_order: i64,
    dose_text: String,
    duration_days: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedTemplate {
    template_type: String,
    title: String,
    payload: Value,
}

pub fn seed_if_empty(conn: &mut rusqlite::Connection) -> Result<(), AppError> {
    let seed: SeedFile = serde_json::from_str(include_str!("seeds/starter.json"))
        .map_err(|err| AppError::validation(format!("starter formulary is invalid: {err}")))?;
    with_immediate(conn, |tx| {
        if !clinic_is_fresh(tx)? {
            return Ok(());
        }
        let now = now_iso();
        for drug in &seed.drugs {
            insert_drug(tx, drug, &now)?;
        }
        for group in &seed.groups {
            insert_group(tx, group, &now)?;
        }
        for template in &seed.templates {
            insert_template(tx, template, &now)?;
        }
        Ok(())
    })
}

fn clinic_is_fresh(tx: &Transaction) -> Result<bool, AppError> {
    for sql in [
        "SELECT 1 FROM formulary_drugs LIMIT 1",
        "SELECT 1 FROM rx_groups LIMIT 1",
        "SELECT 1 FROM clinical_templates LIMIT 1",
        "SELECT 1 FROM patients LIMIT 1",
        "SELECT 1 FROM visits LIMIT 1",
    ] {
        match tx.query_row(sql, [], |row| row.get::<_, i64>(0)) {
            Ok(_) => return Ok(false),
            Err(rusqlite::Error::QueryReturnedNoRows) => {}
            Err(err) => return Err(err.into()),
        }
    }
    Ok(true)
}

fn parse_formulation(value: &str) -> Result<&str, AppError> {
    match value {
        "TAB" | "CAP" | "SYP" | "MDI" | "DPI" | "RESPULE" | "INJ" | "DROPS" | "OINT" | "OTHER" => Ok(value),
        _ => Err(AppError::validation(format!("formulation {value} is not valid"))),
    }
}

fn insert_drug(tx: &Transaction, drug: &SeedDrug, now: &str) -> Result<(), AppError> {
    let formulation = parse_formulation(&drug.formulation)?;
    tx.execute(
        "INSERT INTO formulary_drugs (
            id, brand_name, generic_salt, formulation, strength, default_dosage, default_timing,
            default_duration_days, default_device_instruction, is_favorite, usage_count, is_active, created_at
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0, 1, ?11)",
        params![
            Uuid::new_v4().to_string(),
            drug.brand_name,
            drug.generic_salt,
            formulation,
            drug.strength,
            drug.default_dosage,
            drug.default_timing,
            drug.default_duration_days,
            drug.default_device_instruction,
            if drug.is_favorite { 1 } else { 0 },
            now,
        ],
    )?;
    Ok(())
}

fn insert_group(tx: &Transaction, group: &SeedGroup, now: &str) -> Result<(), AppError> {
    let group_id = Uuid::new_v4().to_string();
    tx.execute(
        "INSERT INTO rx_groups (id, name, category, description, created_at) VALUES (?1, ?2, ?3, '', ?4)",
        params![group_id, group.name, group.category, now],
    )?;
    for (index, item) in group.items.iter().enumerate() {
        let formulation = parse_formulation(&item.formulation)?;
        let formulary_id: String = match tx.query_row(
            "SELECT id FROM formulary_drugs
             WHERE brand_name = ?1 AND formulation = ?2 AND strength = ?3
             LIMIT 1",
            params![item.brand_name, formulation, item.strength],
            |row| row.get(0),
        ) {
            Ok(id) => id,
            Err(rusqlite::Error::QueryReturnedNoRows) => {
                return Err(AppError::validation(format!(
                    "starter group {} is missing {} {} {}",
                    group.name, item.brand_name, formulation, item.strength
                )))
            }
            Err(err) => return Err(err.into()),
        };
        let tapered = !item.taper_steps.is_empty();
        if item.is_tapered != tapered {
            return Err(AppError::validation(format!(
                "starter taper flag does not match steps for {} {}",
                group.name, item.brand_name
            )));
        }
        let taper_json = if tapered {
            Some(serde_json::to_string(&item.taper_steps).map_err(|err| AppError::validation(err.to_string()))?)
        } else {
            None
        };
        tx.execute(
            "INSERT INTO rx_group_items (
                id, rx_group_id, formulary_id, brand_name, generic_salt, formulation, strength,
                is_tapered, dosage_pattern, timing, device_instruction, duration_days, taper_steps_json, sort_order
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                Uuid::new_v4().to_string(),
                group_id,
                formulary_id,
                item.brand_name,
                item.generic_salt,
                formulation,
                item.strength,
                if tapered { 1 } else { 0 },
                item.dosage_pattern,
                item.timing,
                item.device_instruction,
                item.duration_days,
                taper_json,
                index as i64,
            ],
        )?;
    }
    Ok(())
}

fn insert_template(tx: &Transaction, template: &SeedTemplate, now: &str) -> Result<(), AppError> {
    if !matches!(
        template.template_type.as_str(),
        "diagnosis" | "advice" | "lab_panel" | "chief_complaint"
    ) {
        return Err(AppError::validation("starter template type is invalid"));
    }
    let payload = serde_json::to_string(&template.payload).map_err(|err| AppError::validation(err.to_string()))?;
    tx.execute(
        "INSERT INTO clinical_templates (id, template_type, title, payload_json, usage_count, created_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5)",
        params![
            Uuid::new_v4().to_string(),
            template.template_type,
            template.title,
            payload,
            now
        ],
    )?;
    Ok(())
}
