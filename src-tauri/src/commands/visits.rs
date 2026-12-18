use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;
use uuid::Uuid;

use crate::commands::formulary::{bounded, parse_formulation};
use crate::commands::rx_groups::TaperStep;
use crate::db::now_iso;
use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Complaint {
    pub symptom: String,
    pub duration: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnosis {
    pub label: String,
    pub icd10_code: Option<String>,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabOrder {
    pub test_name: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ZoneFinding {
    #[serde(default = "default_breath")]
    pub breath_sounds: String,
    #[serde(default = "default_added")]
    pub added: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RespiratoryExam {
    #[serde(default = "default_air")]
    pub air_entry: String,
    #[serde(rename = "RUL", default = "default_zone")]
    pub rul: ZoneFinding,
    #[serde(rename = "RML", default = "default_zone")]
    pub rml: ZoneFinding,
    #[serde(rename = "RLL", default = "default_zone")]
    pub rll: ZoneFinding,
    #[serde(rename = "LUL", default = "default_zone")]
    pub lul: ZoneFinding,
    #[serde(rename = "Lingular", default = "default_zone")]
    pub lingular: ZoneFinding,
    #[serde(rename = "LLL", default = "default_zone")]
    pub lll: ZoneFinding,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vitals {
    #[serde(default)]
    pub bp_systolic: Option<i64>,
    #[serde(default)]
    pub bp_diastolic: Option<i64>,
    #[serde(default)]
    pub pulse_bpm: Option<i64>,
    #[serde(default)]
    pub temp_f: Option<f64>,
    #[serde(default)]
    pub weight_kg: Option<f64>,
    #[serde(default)]
    pub height_cm: Option<f64>,
    #[serde(default)]
    pub rbs_mgdl: Option<i64>,
    #[serde(default)]
    pub spo2_pct: Option<i64>,
    #[serde(default)]
    pub o2_support_lpm: f64,
    #[serde(default)]
    pub resp_rate: Option<i64>,
    #[serde(default)]
    pub pefr_lpm: Option<i64>,
    #[serde(default)]
    pub mmrc_grade: Option<i64>,
    #[serde(default)]
    pub act_or_cat_score: Option<i64>,
    #[serde(default)]
    pub score_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Spirometry {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub pre_fev1_l: Option<f64>,
    #[serde(default)]
    pub pre_fev1_pct_pred: Option<f64>,
    #[serde(default)]
    pub pre_fvc_l: Option<f64>,
    #[serde(default)]
    pub pre_ratio_pct: Option<f64>,
    #[serde(default)]
    pub post_fev1_l: Option<f64>,
    #[serde(default)]
    pub post_fvc_l: Option<f64>,
    #[serde(default)]
    pub reversibility_pct: Option<f64>,
    #[serde(default)]
    pub interpretation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionItem {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub formulary_id: Option<String>,
    pub brand_name: String,
    pub generic_salt: String,
    pub formulation: String,
    #[serde(default)]
    pub strength: String,
    pub is_tapered: bool,
    #[serde(default)]
    pub dosage_pattern: String,
    #[serde(default)]
    pub timing: String,
    #[serde(default)]
    pub device_instruction: String,
    #[serde(default)]
    pub duration_days: Option<i64>,
    #[serde(default)]
    pub sort_order: i64,
    #[serde(default)]
    pub taper_steps: Vec<TaperStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: String,
    pub patient_id: String,
    pub visit_date: String,
    pub status: String,
    pub finalized_at: Option<String>,
    pub copied_from_visit_id: Option<String>,
    pub chief_complaints: Vec<Complaint>,
    pub general_exam_text: String,
    pub respiratory_exam: RespiratoryExam,
    pub diagnoses: Vec<Diagnosis>,
    pub lab_orders: Vec<LabOrder>,
    pub advice_text: String,
    pub follow_up_date: Option<String>,
    pub follow_up_notes: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitPatient {
    pub id: String,
    pub uhid: String,
    pub full_name: String,
    pub sex: String,
    pub dob: Option<String>,
    pub age_years: Option<i64>,
    pub allergies_text: String,
    pub chronic_conditions_text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitBundle {
    pub visit: Visit,
    pub vitals: Vitals,
    pub spirometry: Option<Spirometry>,
    pub items: Vec<PrescriptionItem>,
    pub patient: VisitPatient,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitTimelineItem {
    pub id: String,
    pub visit_date: String,
    pub status: String,
    pub primary_diagnosis: String,
    pub item_count: i64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveVisitDraft {
    pub id: String,
    #[serde(default)]
    pub chief_complaints: Vec<Complaint>,
    #[serde(default)]
    pub general_exam_text: String,
    pub respiratory_exam: RespiratoryExam,
    #[serde(default)]
    pub diagnoses: Vec<Diagnosis>,
    #[serde(default)]
    pub lab_orders: Vec<LabOrder>,
    #[serde(default)]
    pub advice_text: String,
    #[serde(default)]
    pub follow_up_date: Option<String>,
    #[serde(default)]
    pub follow_up_notes: String,
    pub vitals: Vitals,
    #[serde(default)]
    pub spirometry: Option<Spirometry>,
    #[serde(default)]
    pub items: Vec<PrescriptionItem>,
}

struct CleanRx {
    id: String,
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

fn default_air() -> String {
    "equal".to_string()
}

fn default_breath() -> String {
    "vesicular".to_string()
}

fn default_added() -> String {
    "none".to_string()
}

fn default_zone() -> ZoneFinding {
    ZoneFinding {
        breath_sounds: default_breath(),
        added: default_added(),
        note: String::new(),
    }
}

fn default_exam() -> RespiratoryExam {
    RespiratoryExam {
        air_entry: default_air(),
        rul: default_zone(),
        rml: default_zone(),
        rll: default_zone(),
        lul: default_zone(),
        lingular: default_zone(),
        lll: default_zone(),
    }
}

fn empty_vitals() -> Vitals {
    Vitals {
        bp_systolic: None,
        bp_diastolic: None,
        pulse_bpm: None,
        temp_f: None,
        weight_kg: None,
        height_cm: None,
        rbs_mgdl: None,
        spo2_pct: None,
        o2_support_lpm: 0.0,
        resp_rate: None,
        pefr_lpm: None,
        mmrc_grade: None,
        act_or_cat_score: None,
        score_type: None,
    }
}

#[tauri::command]
pub fn create_visit(db: State<Db>, patient_id: String) -> Result<Visit, AppError> {
    let patient_id = require_id(patient_id, "Patient id")?;
    let now = now_iso();
    let id = Uuid::new_v4().to_string();
    let exam = json_text(&default_exam())?;
    db.with_immediate(|tx| {
        let exists: Option<i64> = tx
            .query_row("SELECT 1 FROM patients WHERE id = ?1", [&patient_id], |row| row.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::not_found("Patient not found"));
        }
        tx.execute(
            "INSERT INTO visits (
                id, patient_id, visit_date, status, chief_complaints_json, general_exam_text,
                respiratory_exam_json, diagnoses_json, lab_orders_json, advice_text, follow_up_notes,
                created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'draft', '[]', '', ?4, '[]', '[]', '', '', ?3, ?3)",
            params![id, patient_id, now, exam],
        )?;
        tx.execute(
            "INSERT INTO visit_vitals (visit_id, o2_support_lpm) VALUES (?1, 0)",
            [&id],
        )?;
        load_visit(tx, &id)
    })
}

#[tauri::command]
pub fn get_visit(db: State<Db>, id: String) -> Result<VisitBundle, AppError> {
    let id = require_id(id, "Visit id")?;
    db.with_conn(|conn| load_bundle(conn, &id))
}

#[tauri::command]
pub fn list_visits(db: State<Db>, patient_id: String) -> Result<Vec<VisitTimelineItem>, AppError> {
    let patient_id = require_id(patient_id, "Patient id")?;
    db.with_conn(|conn| {
        let mut stmt = conn.prepare(
            "SELECT id, visit_date, status, diagnoses_json,
                    (SELECT COUNT(*) FROM prescription_items WHERE visit_id = visits.id)
             FROM visits
             WHERE patient_id = ?1
             ORDER BY visit_date DESC, created_at DESC",
        )?;
        let rows = stmt.query_map([&patient_id], |row| {
            let diagnoses_json: String = row.get(3)?;
            let item_count: i64 = row.get(4)?;
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, diagnoses_json, item_count))
        })?;
        let mut items = Vec::new();
        for row in rows {
            let (id, visit_date, status, diagnoses_json, item_count) = row?;
            let diagnoses: Vec<Diagnosis> = parse_json(&diagnoses_json, "diagnoses")?;
            items.push(VisitTimelineItem {
                id,
                visit_date,
                status,
                primary_diagnosis: primary_label(&diagnoses),
                item_count,
            });
        }
        Ok(items)
    })
}

#[tauri::command]
pub fn save_visit_draft(db: State<Db>, draft: SaveVisitDraft) -> Result<VisitBundle, AppError> {
    let id = require_id(draft.id, "Visit id")?;
    let complaints = clean_complaints(draft.chief_complaints)?;
    let exam = clean_exam(draft.respiratory_exam)?;
    let diagnoses = clean_diagnoses(draft.diagnoses)?;
    let labs = clean_labs(draft.lab_orders)?;
    let general = bounded("General exam", &draft.general_exam_text, 0, 4000)?;
    let advice = bounded("Advice", &draft.advice_text, 0, 4000)?;
    let follow_notes = bounded("Follow-up notes", &draft.follow_up_notes, 0, 1000)?;
    let follow_date = clean_date(draft.follow_up_date)?;
    let vitals = clean_vitals(draft.vitals)?;
    let spirometry = clean_spirometry(draft.spirometry)?;
    let items = clean_items(&draft.items)?;
    let now = now_iso();
    db.with_immediate(|tx| {
        ensure_draft(tx, &id)?;
        tx.execute(
            "UPDATE visits SET
                chief_complaints_json = ?1,
                general_exam_text = ?2,
                respiratory_exam_json = ?3,
                diagnoses_json = ?4,
                lab_orders_json = ?5,
                advice_text = ?6,
                follow_up_date = ?7,
                follow_up_notes = ?8,
                updated_at = ?9
             WHERE id = ?10",
            params![
                json_text(&complaints)?,
                general,
                json_text(&exam)?,
                json_text(&diagnoses)?,
                json_text(&labs)?,
                advice,
                follow_date,
                follow_notes,
                now,
                id,
            ],
        )?;
        write_vitals(tx, &id, &vitals)?;
        write_spirometry(tx, &id, spirometry)?;
        tx.execute("DELETE FROM prescription_items WHERE visit_id = ?1", [&id])?;
        insert_items(tx, &id, &items)?;
        load_bundle(tx, &id)
    })
}

#[tauri::command]
pub fn copy_last_rx(db: State<Db>, visit_id: String, replace: bool) -> Result<VisitBundle, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let patient_id = ensure_draft(tx, &visit_id)?;
        let source_id = find_rx_source(tx, &patient_id, &visit_id)?;
        let count: i64 = tx.query_row(
            "SELECT COUNT(*) FROM prescription_items WHERE visit_id = ?1",
            [&visit_id],
            |row| row.get(0),
        )?;
        if count > 0 && !replace {
            return Err(AppError::validation("This visit already has a prescription"));
        }
        if count > 0 {
            tx.execute("DELETE FROM prescription_items WHERE visit_id = ?1", [&visit_id])?;
        }
        let source_items = load_items(tx, &source_id)?;
        let copied = source_items
            .into_iter()
            .map(|item| CleanRx {
                id: Uuid::new_v4().to_string(),
                formulary_id: item.formulary_id,
                brand_name: item.brand_name,
                generic_salt: item.generic_salt,
                formulation: item.formulation,
                strength: item.strength,
                dosage_pattern: item.dosage_pattern,
                timing: item.timing,
                device_instruction: item.device_instruction,
                duration_days: item.duration_days,
                taper_steps: item.taper_steps,
            })
            .collect::<Vec<_>>();
        insert_items(tx, &visit_id, &copied)?;
        tx.execute(
            "UPDATE visits SET copied_from_visit_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![source_id, now, visit_id],
        )?;
        load_bundle(tx, &visit_id)
    })
}

#[tauri::command]
pub fn apply_rx_group(db: State<Db>, visit_id: String, rx_group_id: String) -> Result<VisitBundle, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let rx_group_id = require_id(rx_group_id, "Rx group id")?;
    let now = now_iso();
    db.with_immediate(|tx| {
        ensure_draft(tx, &visit_id)?;
        let group: Option<i64> = tx
            .query_row("SELECT 1 FROM rx_groups WHERE id = ?1", [&rx_group_id], |row| row.get(0))
            .optional()?;
        if group.is_none() {
            return Err(AppError::not_found("Rx group not found"));
        }
        let pending = {
            let mut stmt = tx.prepare(
                "SELECT formulary_id, brand_name, generic_salt, formulation, strength, dosage_pattern,
                        timing, device_instruction, duration_days, taper_steps_json
                 FROM rx_group_items
                 WHERE rx_group_id = ?1
                 ORDER BY sort_order, rowid",
            )?;
            let rows = stmt.query_map([&rx_group_id], |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<i64>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                ))
            })?;
            let mut pending = Vec::new();
            for row in rows {
                let (formulary_id, brand, salt, formulation, strength, dosage, timing, device, duration, taper_json) = row?;
                let steps = match taper_json.as_deref() {
                    Some(raw) if !raw.trim().is_empty() => serde_json::from_str::<Vec<TaperStep>>(raw)
                        .map_err(|_| AppError::validation("Rx group taper data is invalid"))?,
                    _ => Vec::new(),
                };
                pending.push(PrescriptionItem {
                    id: Uuid::new_v4().to_string(),
                    formulary_id,
                    brand_name: brand,
                    generic_salt: salt,
                    formulation,
                    strength,
                    is_tapered: !steps.is_empty(),
                    dosage_pattern: dosage.unwrap_or_default(),
                    timing: timing.unwrap_or_default(),
                    device_instruction: device.unwrap_or_default(),
                    duration_days: duration,
                    sort_order: 0,
                    taper_steps: steps,
                });
            }
            pending
        };
        let clean = clean_items(&pending)?;
        insert_items(tx, &visit_id, &clean)?;
        tx.execute("UPDATE visits SET updated_at = ?1 WHERE id = ?2", params![now, visit_id])?;
        load_bundle(tx, &visit_id)
    })
}

#[tauri::command]
pub fn apply_template(db: State<Db>, visit_id: String, template_id: String) -> Result<VisitBundle, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let template_id = require_id(template_id, "Template id")?;
    let now = now_iso();
    db.with_immediate(|tx| {
        ensure_draft(tx, &visit_id)?;
        let template = tx
            .query_row(
                "SELECT template_type, payload_json FROM clinical_templates WHERE id = ?1",
                [&template_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((template_type, payload_json)) = template else {
            return Err(AppError::not_found("Template not found"));
        };
        let payload: Value = parse_json(&payload_json, "template")?;
        let mut visit = load_visit(tx, &visit_id)?;
        match template_type.as_str() {
            "chief_complaint" => {
                let text = payload_text(&payload)?;
                visit.chief_complaints.push(Complaint {
                    symptom: text,
                    duration: String::new(),
                    notes: String::new(),
                });
                visit.chief_complaints = clean_complaints(visit.chief_complaints)?;
            }
            "diagnosis" => {
                let text = payload_text(&payload)?;
                let is_primary = !visit.diagnoses.iter().any(|item| item.is_primary);
                visit.diagnoses.push(Diagnosis {
                    label: text,
                    icd10_code: None,
                    is_primary,
                });
                visit.diagnoses = clean_diagnoses(visit.diagnoses)?;
            }
            "advice" => {
                let text = payload_text(&payload)?;
                visit.advice_text = if visit.advice_text.trim().is_empty() {
                    text
                } else {
                    format!("{}\n{text}", visit.advice_text)
                };
                visit.advice_text = bounded("Advice", &visit.advice_text, 0, 4000)?;
            }
            "lab_panel" => {
                let tests = payload
                    .get("tests")
                    .and_then(Value::as_array)
                    .ok_or_else(|| AppError::validation("Lab panel needs a tests list"))?;
                for test in tests {
                    let name = test.as_str().unwrap_or("").trim();
                    if name.is_empty() {
                        continue;
                    }
                    visit.lab_orders.push(LabOrder {
                        test_name: name.to_string(),
                        notes: String::new(),
                    });
                }
                visit.lab_orders = clean_labs(visit.lab_orders)?;
            }
            _ => return Err(AppError::validation("Template type is invalid")),
        }
        tx.execute(
            "UPDATE visits SET chief_complaints_json = ?1, diagnoses_json = ?2, lab_orders_json = ?3, advice_text = ?4, updated_at = ?5 WHERE id = ?6",
            params![
                json_text(&visit.chief_complaints)?,
                json_text(&visit.diagnoses)?,
                json_text(&visit.lab_orders)?,
                visit.advice_text,
                now,
                visit_id,
            ],
        )?;
        tx.execute(
            "UPDATE clinical_templates SET usage_count = usage_count + 1 WHERE id = ?1",
            [&template_id],
        )?;
        load_bundle(tx, &visit_id)
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitAddendum {
    pub id: String,
    pub note: String,
    pub created_at: String,
}

#[tauri::command]
pub fn finalize_visit(db: State<Db>, visit_id: String) -> Result<VisitBundle, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let status: Option<String> = tx
            .query_row("SELECT status FROM visits WHERE id = ?1", [&visit_id], |row| row.get(0))
            .optional()?;
        match status.as_deref() {
            None => return Err(AppError::not_found("Visit not found")),
            Some("finalized") => return Err(AppError::validation("This visit is already finalized")),
            Some("draft") => {}
            Some(_) => return Err(AppError::validation("Visit status is invalid")),
        }
        let bundle = load_bundle(tx, &visit_id)?;
        let has_complaint = bundle.visit.chief_complaints.iter().any(|item| !item.symptom.trim().is_empty());
        let has_diagnosis = bundle.visit.diagnoses.iter().any(|item| !item.label.trim().is_empty());
        if !has_complaint && !has_diagnosis && bundle.items.is_empty() {
            return Err(AppError::validation(
                "Add at least a complaint, diagnosis, or prescription before finalizing.",
            ));
        }
        tx.execute(
            "UPDATE visits SET status = 'finalized', finalized_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, visit_id],
        )?;
        tx.execute(
            "UPDATE formulary_drugs SET usage_count = usage_count + 1
             WHERE id IN (
                SELECT DISTINCT formulary_id FROM prescription_items
                WHERE visit_id = ?1 AND formulary_id IS NOT NULL
             )",
            [&visit_id],
        )?;
        load_bundle(tx, &visit_id)
    })
}

#[tauri::command]
pub fn add_visit_addendum(db: State<Db>, visit_id: String, note: String) -> Result<VisitAddendum, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    let note = crate::commands::formulary::bounded("Addendum", &note, 1, 2000)?;
    let now = now_iso();
    db.with_immediate(|tx| {
        let status: Option<String> = tx
            .query_row("SELECT status FROM visits WHERE id = ?1", [&visit_id], |row| row.get(0))
            .optional()?;
        match status.as_deref() {
            None => return Err(AppError::not_found("Visit not found")),
            Some("finalized") => {}
            Some(_) => return Err(AppError::validation("Addenda are allowed only after the visit is finalized")),
        }
        let id = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO visit_addenda (id, visit_id, note, created_at) VALUES (?1, ?2, ?3, ?4)",
            params![id, visit_id, note, now],
        )?;
        Ok(VisitAddendum { id, note, created_at: now })
    })
}

#[tauri::command]
pub fn list_visit_addenda(db: State<Db>, visit_id: String) -> Result<Vec<VisitAddendum>, AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    db.with_conn(|conn| load_addenda(conn, &visit_id))
}

#[tauri::command]
pub fn delete_draft_visit(db: State<Db>, visit_id: String) -> Result<(), AppError> {
    let visit_id = require_id(visit_id, "Visit id")?;
    db.with_immediate(|tx| {
        let changed = tx.execute("DELETE FROM visits WHERE id = ?1 AND status = 'draft'", [&visit_id])?;
        if changed == 0 {
            let exists: Option<String> = tx
                .query_row("SELECT status FROM visits WHERE id = ?1", [&visit_id], |row| row.get(0))
                .optional()?;
            return match exists.as_deref() {
                None => Err(AppError::not_found("Visit not found")),
                Some(_) => Err(AppError::validation("Only a draft visit can be deleted")),
            };
        }
        Ok(())
    })
}

pub(crate) fn load_addenda(conn: &rusqlite::Connection, visit_id: &str) -> Result<Vec<VisitAddendum>, AppError> {
    let mut stmt = conn.prepare(
        "SELECT id, note, created_at FROM visit_addenda WHERE visit_id = ?1 ORDER BY created_at, rowid",
    )?;
    let rows = stmt.query_map([visit_id], |row| {
        Ok(VisitAddendum {
            id: row.get(0)?,
            note: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;
    let mut notes = Vec::new();
    for row in rows {
        notes.push(row?);
    }
    Ok(notes)
}

fn require_id(id: String, label: &str) -> Result<String, AppError> {
    let trimmed = id.trim().to_string();
    if trimmed.is_empty() {
        return Err(AppError::validation(format!("{label} is required")));
    }
    Ok(trimmed)
}

fn ensure_draft(conn: &rusqlite::Connection, id: &str) -> Result<String, AppError> {
    let row: Option<(String, String)> = conn
        .query_row("SELECT patient_id, status FROM visits WHERE id = ?1", [id], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .optional()?;
    let Some((patient_id, status)) = row else {
        return Err(AppError::not_found("Visit not found"));
    };
    if status == "finalized" {
        return Err(AppError::visit_finalized("This visit is finalized"));
    }
    if status != "draft" {
        return Err(AppError::validation("Visit status is invalid"));
    }
    Ok(patient_id)
}

fn find_rx_source(conn: &rusqlite::Connection, patient_id: &str, visit_id: &str) -> Result<String, AppError> {
    if let Some(id) = source_with_status(conn, patient_id, visit_id, "finalized")? {
        return Ok(id);
    }
    source_with_status(conn, patient_id, visit_id, "draft")?
        .ok_or_else(|| AppError::not_found("No earlier prescription to copy"))
}

fn source_with_status(
    conn: &rusqlite::Connection,
    patient_id: &str,
    visit_id: &str,
    status: &str,
) -> Result<Option<String>, AppError> {
    let id = conn
        .query_row(
            "SELECT v.id FROM visits v
             WHERE v.patient_id = ?1 AND v.id != ?2 AND v.status = ?3
               AND EXISTS (SELECT 1 FROM prescription_items p WHERE p.visit_id = v.id)
             ORDER BY v.visit_date DESC, v.created_at DESC
             LIMIT 1",
            params![patient_id, visit_id, status],
            |row| row.get(0),
        )
        .optional()?;
    Ok(id)
}

fn clean_complaints(items: Vec<Complaint>) -> Result<Vec<Complaint>, AppError> {
    let mut clean = Vec::new();
    for item in items {
        if item.symptom.trim().is_empty() && item.duration.trim().is_empty() && item.notes.trim().is_empty() {
            continue;
        }
        clean.push(Complaint {
            symptom: bounded("Symptom", &item.symptom, 1, 200)?,
            duration: bounded("Duration", &item.duration, 0, 80)?,
            notes: bounded("Complaint notes", &item.notes, 0, 500)?,
        });
    }
    if clean.len() > 40 {
        return Err(AppError::validation("A visit can have at most 40 complaints"));
    }
    Ok(clean)
}

fn clean_diagnoses(items: Vec<Diagnosis>) -> Result<Vec<Diagnosis>, AppError> {
    let mut clean = Vec::new();
    for item in items {
        let code = item.icd10_code.unwrap_or_default();
        if item.label.trim().is_empty() && code.trim().is_empty() {
            continue;
        }
        let icd = bounded("ICD code", &code, 0, 16)?;
        clean.push(Diagnosis {
            label: bounded("Diagnosis", &item.label, 1, 200)?,
            icd10_code: if icd.is_empty() { None } else { Some(icd) },
            is_primary: item.is_primary,
        });
    }
    if clean.len() > 20 {
        return Err(AppError::validation("A visit can have at most 20 diagnoses"));
    }
    let primaries = clean.iter().filter(|item| item.is_primary).count();
    if primaries > 1 {
        return Err(AppError::validation("Only one diagnosis can be primary"));
    }
    if primaries == 0 {
        if let Some(first) = clean.first_mut() {
            first.is_primary = true;
        }
    }
    Ok(clean)
}

fn clean_labs(items: Vec<LabOrder>) -> Result<Vec<LabOrder>, AppError> {
    let mut clean = Vec::new();
    for item in items {
        if item.test_name.trim().is_empty() && item.notes.trim().is_empty() {
            continue;
        }
        clean.push(LabOrder {
            test_name: bounded("Lab test", &item.test_name, 1, 120)?,
            notes: bounded("Lab notes", &item.notes, 0, 200)?,
        });
    }
    if clean.len() > 40 {
        return Err(AppError::validation("A visit can have at most 40 lab orders"));
    }
    Ok(clean)
}

fn clean_exam(exam: RespiratoryExam) -> Result<RespiratoryExam, AppError> {
    Ok(RespiratoryExam {
        air_entry: one_of("Air entry", &exam.air_entry, &["equal", "reducedRight", "reducedLeft", "absent"])?.to_string(),
        rul: clean_zone(exam.rul)?,
        rml: clean_zone(exam.rml)?,
        rll: clean_zone(exam.rll)?,
        lul: clean_zone(exam.lul)?,
        lingular: clean_zone(exam.lingular)?,
        lll: clean_zone(exam.lll)?,
    })
}

fn clean_zone(zone: ZoneFinding) -> Result<ZoneFinding, AppError> {
    Ok(ZoneFinding {
        breath_sounds: one_of(
            "Breath sounds",
            &zone.breath_sounds,
            &["vesicular", "bronchial", "diminished", "absent"],
        )?
        .to_string(),
        added: one_of(
            "Added sounds",
            &zone.added,
            &["none", "wheeze", "crackles", "rhonchi", "pleuralRub"],
        )?
        .to_string(),
        note: bounded("Zone note", &zone.note, 0, 300)?,
    })
}

fn one_of<'a>(label: &str, value: &'a str, allowed: &[&str]) -> Result<&'a str, AppError> {
    let trimmed = value.trim();
    if allowed.contains(&trimmed) {
        Ok(trimmed)
    } else {
        Err(AppError::validation(format!("{label} is invalid")))
    }
}

fn clean_vitals(vitals: Vitals) -> Result<Vitals, AppError> {
    let (score_type, score) = clean_score(vitals.score_type, vitals.act_or_cat_score)?;
    let o2 = in_f64("Oxygen", Some(vitals.o2_support_lpm), 0.0, 15.0)?.unwrap_or(0.0);
    Ok(Vitals {
        bp_systolic: in_i64("Systolic BP", vitals.bp_systolic, 50, 260)?,
        bp_diastolic: in_i64("Diastolic BP", vitals.bp_diastolic, 20, 180)?,
        pulse_bpm: in_i64("Pulse", vitals.pulse_bpm, 20, 250)?,
        temp_f: in_f64("Temperature", vitals.temp_f, 90.0, 110.0)?,
        weight_kg: in_f64("Weight", vitals.weight_kg, 0.5, 400.0)?,
        height_cm: in_f64("Height", vitals.height_cm, 30.0, 250.0)?,
        rbs_mgdl: in_i64("RBS", vitals.rbs_mgdl, 1, 2000)?,
        spo2_pct: in_i64("SpO2", vitals.spo2_pct, 0, 100)?,
        o2_support_lpm: o2,
        resp_rate: in_i64("Respiratory rate", vitals.resp_rate, 4, 80)?,
        pefr_lpm: in_i64("PEFR", vitals.pefr_lpm, 30, 900)?,
        mmrc_grade: in_i64("mMRC", vitals.mmrc_grade, 0, 4)?,
        act_or_cat_score: score,
        score_type,
    })
}

fn clean_score(score_type: Option<String>, score: Option<i64>) -> Result<(Option<String>, Option<i64>), AppError> {
    let kind = score_type.unwrap_or_default();
    let kind = kind.trim();
    match (kind.is_empty(), score) {
        (true, None) => Ok((None, None)),
        (false, Some(score)) => {
            let (label, min, max) = match kind {
                "ACT" => ("ACT", 5, 25),
                "CAT" => ("CAT", 0, 40),
                _ => return Err(AppError::validation("Score type must be ACT or CAT")),
            };
            if !(min..=max).contains(&score) {
                return Err(AppError::validation(format!("{label} score must be between {min} and {max}")));
            }
            Ok((Some(label.to_string()), Some(score)))
        }
        _ => Err(AppError::validation("Score type and score must both be set or both be empty")),
    }
}

fn clean_spirometry(value: Option<Spirometry>) -> Result<Option<Spirometry>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let interpretation = bounded("Interpretation", &value.interpretation, 0, 400)?;
    let blank = value.pre_fev1_l.is_none()
        && value.pre_fev1_pct_pred.is_none()
        && value.pre_fvc_l.is_none()
        && value.pre_ratio_pct.is_none()
        && value.post_fev1_l.is_none()
        && value.post_fvc_l.is_none()
        && interpretation.is_empty();
    if blank {
        return Ok(None);
    }
    let pre_fev1 = in_f64("Pre FEV1", value.pre_fev1_l, 0.0, 10.0)?;
    let post_fev1 = in_f64("Post FEV1", value.post_fev1_l, 0.0, 10.0)?;
    let reversibility = match (pre_fev1, post_fev1) {
        (Some(pre), Some(post)) if pre > 0.0 => Some((post - pre) / pre * 100.0),
        _ => None,
    };
    let id = if value.id.trim().is_empty() {
        Uuid::new_v4().to_string()
    } else {
        value.id.trim().to_string()
    };
    Ok(Some(Spirometry {
        id,
        pre_fev1_l: pre_fev1,
        pre_fev1_pct_pred: in_f64("FEV1 % predicted", value.pre_fev1_pct_pred, 0.0, 200.0)?,
        pre_fvc_l: in_f64("Pre FVC", value.pre_fvc_l, 0.0, 10.0)?,
        pre_ratio_pct: in_f64("FEV1/FVC", value.pre_ratio_pct, 0.0, 150.0)?,
        post_fev1_l: post_fev1,
        post_fvc_l: in_f64("Post FVC", value.post_fvc_l, 0.0, 10.0)?,
        reversibility_pct: reversibility,
        interpretation,
    }))
}

fn clean_items(items: &[PrescriptionItem]) -> Result<Vec<CleanRx>, AppError> {
    if items.len() > 40 {
        return Err(AppError::validation("A visit can have at most 40 medicines"));
    }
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
        if item.taper_steps.len() > 20 {
            return Err(AppError::validation("A taper can have at most 20 steps"));
        }
        let mut steps = Vec::new();
        for (index, step) in item.taper_steps.iter().enumerate() {
            if !(1..=3650).contains(&step.duration_days) {
                return Err(AppError::validation("Each taper step needs a duration of 1 to 3650 days"));
            }
            steps.push(TaperStep {
                step_order: (index as i64) + 1,
                dose_text: bounded("Taper dose", &step.dose_text, 1, 80)?,
                duration_days: step.duration_days,
            });
        }
        let formulary_id = item
            .formulary_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        let id = if item.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            item.id.trim().to_string()
        };
        clean.push(CleanRx {
            id,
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

fn clean_date(value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let bytes = trimmed.as_bytes();
    let ok = bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes.iter().enumerate().all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    if !ok {
        return Err(AppError::validation("Follow-up date must be YYYY-MM-DD"));
    }
    Ok(Some(trimmed.to_string()))
}

fn in_i64(label: &str, value: Option<i64>, min: i64, max: i64) -> Result<Option<i64>, AppError> {
    match value {
        None => Ok(None),
        Some(number) if (min..=max).contains(&number) => Ok(Some(number)),
        Some(_) => Err(AppError::validation(format!("{label} must be between {min} and {max}"))),
    }
}

fn in_f64(label: &str, value: Option<f64>, min: f64, max: f64) -> Result<Option<f64>, AppError> {
    match value {
        None => Ok(None),
        Some(number) if number.is_finite() && number >= min && number <= max => Ok(Some(number)),
        Some(_) => Err(AppError::validation(format!("{label} must be between {min} and {max}"))),
    }
}

fn payload_text(payload: &Value) -> Result<String, AppError> {
    payload
        .get("text")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .ok_or_else(|| AppError::validation("Template text is required"))
}

fn json_text<T: Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value).map_err(|err| AppError::db(err.to_string()))
}

fn parse_json<T: for<'de> Deserialize<'de>>(raw: &str, label: &str) -> Result<T, AppError> {
    serde_json::from_str(raw).map_err(|_| AppError::db(format!("invalid {label}")))
}

fn primary_label(diagnoses: &[Diagnosis]) -> String {
    diagnoses
        .iter()
        .find(|item| item.is_primary)
        .or_else(|| diagnoses.first())
        .map(|item| item.label.clone())
        .unwrap_or_default()
}

fn write_vitals(conn: &rusqlite::Connection, visit_id: &str, vitals: &Vitals) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO visit_vitals (
            visit_id, bp_systolic, bp_diastolic, pulse_bpm, temp_f, weight_kg, height_cm, rbs_mgdl,
            spo2_pct, o2_support_lpm, resp_rate, pefr_lpm, mmrc_grade, act_or_cat_score, score_type
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
         ON CONFLICT(visit_id) DO UPDATE SET
            bp_systolic = excluded.bp_systolic,
            bp_diastolic = excluded.bp_diastolic,
            pulse_bpm = excluded.pulse_bpm,
            temp_f = excluded.temp_f,
            weight_kg = excluded.weight_kg,
            height_cm = excluded.height_cm,
            rbs_mgdl = excluded.rbs_mgdl,
            spo2_pct = excluded.spo2_pct,
            o2_support_lpm = excluded.o2_support_lpm,
            resp_rate = excluded.resp_rate,
            pefr_lpm = excluded.pefr_lpm,
            mmrc_grade = excluded.mmrc_grade,
            act_or_cat_score = excluded.act_or_cat_score,
            score_type = excluded.score_type",
        params![
            visit_id,
            vitals.bp_systolic,
            vitals.bp_diastolic,
            vitals.pulse_bpm,
            vitals.temp_f,
            vitals.weight_kg,
            vitals.height_cm,
            vitals.rbs_mgdl,
            vitals.spo2_pct,
            vitals.o2_support_lpm,
            vitals.resp_rate,
            vitals.pefr_lpm,
            vitals.mmrc_grade,
            vitals.act_or_cat_score,
            vitals.score_type,
        ],
    )?;
    Ok(())
}

fn write_spirometry(conn: &rusqlite::Connection, visit_id: &str, spirometry: Option<Spirometry>) -> Result<(), AppError> {
    conn.execute("DELETE FROM spirometry_records WHERE visit_id = ?1", [visit_id])?;
    let Some(row) = spirometry else {
        return Ok(());
    };
    conn.execute(
        "INSERT INTO spirometry_records (
            id, visit_id, pre_fev1_l, pre_fev1_pct_pred, pre_fvc_l, pre_ratio_pct,
            post_fev1_l, post_fvc_l, reversibility_pct, interpretation
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            row.id,
            visit_id,
            row.pre_fev1_l,
            row.pre_fev1_pct_pred,
            row.pre_fvc_l,
            row.pre_ratio_pct,
            row.post_fev1_l,
            row.post_fvc_l,
            row.reversibility_pct,
            row.interpretation,
        ],
    )?;
    Ok(())
}

fn insert_items(conn: &rusqlite::Connection, visit_id: &str, items: &[CleanRx]) -> Result<(), AppError> {
    for (index, item) in items.iter().enumerate() {
        let formulary_id = live_formulary_id(conn, item.formulary_id.clone())?;
        conn.execute(
            "INSERT INTO prescription_items (
                id, visit_id, formulary_id, brand_name, generic_salt, formulation, strength, is_tapered,
                dosage_pattern, timing, device_instruction, duration_days, sort_order
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            params![
                item.id,
                visit_id,
                formulary_id,
                item.brand_name,
                item.generic_salt,
                item.formulation,
                item.strength,
                i64::from(!item.taper_steps.is_empty()),
                item.dosage_pattern,
                item.timing,
                item.device_instruction,
                item.duration_days,
                index as i64,
            ],
        )?;
        for step in &item.taper_steps {
            conn.execute(
                "INSERT INTO prescription_taper_steps (id, prescription_item_id, step_order, dose_text, duration_days)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![Uuid::new_v4().to_string(), item.id, step.step_order, step.dose_text, step.duration_days],
            )?;
        }
    }
    Ok(())
}

fn live_formulary_id(conn: &rusqlite::Connection, id: Option<String>) -> Result<Option<String>, AppError> {
    let Some(id) = id else {
        return Ok(None);
    };
    let found: Option<i64> = conn
        .query_row("SELECT 1 FROM formulary_drugs WHERE id = ?1", [&id], |row| row.get(0))
        .optional()?;
    Ok(found.map(|_| id))
}

pub(crate) fn load_bundle(conn: &rusqlite::Connection, id: &str) -> Result<VisitBundle, AppError> {
    let visit = load_visit(conn, id)?;
    let patient = load_patient_header(conn, &visit.patient_id)?;
    Ok(VisitBundle {
        vitals: load_vitals(conn, id)?,
        spirometry: load_spirometry(conn, id)?,
        items: load_items(conn, id)?,
        patient,
        visit,
    })
}

fn load_visit(conn: &rusqlite::Connection, id: &str) -> Result<Visit, AppError> {
    conn.query_row(
        "SELECT id, patient_id, visit_date, status, finalized_at, copied_from_visit_id,
                chief_complaints_json, general_exam_text, respiratory_exam_json, diagnoses_json,
                lab_orders_json, advice_text, follow_up_date, follow_up_notes, created_at, updated_at
         FROM visits WHERE id = ?1",
        [id],
        |row| {
            let complaints: String = row.get(6)?;
            let exam: String = row.get(8)?;
            let diagnoses: String = row.get(9)?;
            let labs: String = row.get(10)?;
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                complaints,
                row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                exam,
                diagnoses,
                labs,
                row.get::<_, Option<String>>(11)?.unwrap_or_default(),
                row.get::<_, Option<String>>(12)?,
                row.get::<_, Option<String>>(13)?.unwrap_or_default(),
                row.get::<_, String>(14)?,
                row.get::<_, String>(15)?,
            ))
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Visit not found"))
    .and_then(|row| {
        Ok(Visit {
            id: row.0,
            patient_id: row.1,
            visit_date: row.2,
            status: row.3,
            finalized_at: row.4,
            copied_from_visit_id: row.5,
            chief_complaints: parse_json(&row.6, "complaints")?,
            general_exam_text: row.7,
            respiratory_exam: parse_json(&row.8, "respiratory exam").unwrap_or_else(|_| default_exam()),
            diagnoses: parse_json(&row.9, "diagnoses")?,
            lab_orders: parse_json(&row.10, "labs")?,
            advice_text: row.11,
            follow_up_date: row.12,
            follow_up_notes: row.13,
            created_at: row.14,
            updated_at: row.15,
        })
    })
}

fn load_patient_header(conn: &rusqlite::Connection, id: &str) -> Result<VisitPatient, AppError> {
    conn.query_row(
        "SELECT id, uhid, full_name, sex, dob, age_years, allergies_text, chronic_conditions_text FROM patients WHERE id = ?1",
        [id],
        |row| {
            Ok(VisitPatient {
                id: row.get(0)?,
                uhid: row.get(1)?,
                full_name: row.get(2)?,
                sex: row.get(3)?,
                dob: row.get(4)?,
                age_years: row.get(5)?,
                allergies_text: row.get(6)?,
                chronic_conditions_text: row.get(7)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| AppError::not_found("Patient not found"))
}

fn load_vitals(conn: &rusqlite::Connection, visit_id: &str) -> Result<Vitals, AppError> {
    let row = conn
        .query_row(
            "SELECT bp_systolic, bp_diastolic, pulse_bpm, temp_f, weight_kg, height_cm, rbs_mgdl,
                    spo2_pct, o2_support_lpm, resp_rate, pefr_lpm, mmrc_grade, act_or_cat_score, score_type
             FROM visit_vitals WHERE visit_id = ?1",
            [visit_id],
            |row| {
                Ok(Vitals {
                    bp_systolic: row.get(0)?,
                    bp_diastolic: row.get(1)?,
                    pulse_bpm: row.get(2)?,
                    temp_f: row.get(3)?,
                    weight_kg: row.get(4)?,
                    height_cm: row.get(5)?,
                    rbs_mgdl: row.get(6)?,
                    spo2_pct: row.get(7)?,
                    o2_support_lpm: row.get::<_, Option<f64>>(8)?.unwrap_or(0.0),
                    resp_rate: row.get(9)?,
                    pefr_lpm: row.get(10)?,
                    mmrc_grade: row.get(11)?,
                    act_or_cat_score: row.get(12)?,
                    score_type: row.get(13)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or_else(empty_vitals))
}

fn load_spirometry(conn: &rusqlite::Connection, visit_id: &str) -> Result<Option<Spirometry>, AppError> {
    let row = conn
        .query_row(
            "SELECT id, pre_fev1_l, pre_fev1_pct_pred, pre_fvc_l, pre_ratio_pct, post_fev1_l, post_fvc_l, reversibility_pct, interpretation
             FROM spirometry_records WHERE visit_id = ?1 ORDER BY rowid DESC LIMIT 1",
            [visit_id],
            |row| {
                Ok(Spirometry {
                    id: row.get(0)?,
                    pre_fev1_l: row.get(1)?,
                    pre_fev1_pct_pred: row.get(2)?,
                    pre_fvc_l: row.get(3)?,
                    pre_ratio_pct: row.get(4)?,
                    post_fev1_l: row.get(5)?,
                    post_fvc_l: row.get(6)?,
                    reversibility_pct: row.get(7)?,
                    interpretation: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
                })
            },
        )
        .optional()?;
    Ok(row)
}

fn load_items(conn: &rusqlite::Connection, visit_id: &str) -> Result<Vec<PrescriptionItem>, AppError> {
    let mut items = {
        let mut stmt = conn.prepare(
            "SELECT id, formulary_id, brand_name, generic_salt, formulation, strength, is_tapered,
                    dosage_pattern, timing, device_instruction, duration_days, sort_order
             FROM prescription_items WHERE visit_id = ?1 ORDER BY sort_order, rowid",
        )?;
        let rows = stmt.query_map([visit_id], |row| {
            let tapered: i64 = row.get(6)?;
            Ok(PrescriptionItem {
                id: row.get(0)?,
                formulary_id: row.get(1)?,
                brand_name: row.get(2)?,
                generic_salt: row.get(3)?,
                formulation: row.get(4)?,
                strength: row.get(5)?,
                is_tapered: tapered != 0,
                dosage_pattern: row.get::<_, Option<String>>(7)?.unwrap_or_default(),
                timing: row.get::<_, Option<String>>(8)?.unwrap_or_default(),
                device_instruction: row.get::<_, Option<String>>(9)?.unwrap_or_default(),
                duration_days: row.get(10)?,
                sort_order: row.get(11)?,
                taper_steps: Vec::new(),
            })
        })?;
        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        items
    };
    for item in &mut items {
        let item_id = item.id.clone();
        let mut steps_stmt = conn.prepare(
            "SELECT step_order, dose_text, duration_days FROM prescription_taper_steps
             WHERE prescription_item_id = ?1 ORDER BY step_order",
        )?;
        let step_rows = steps_stmt.query_map([item_id], |row| {
            Ok(TaperStep {
                step_order: row.get(0)?,
                dose_text: row.get(1)?,
                duration_days: row.get(2)?,
            })
        })?;
        let mut steps = Vec::new();
        for step in step_rows {
            steps.push(step?);
        }
        item.taper_steps = steps;
    }
    Ok(items)
}
