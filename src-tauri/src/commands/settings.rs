use rusqlite::{params, OptionalExtension, Transaction};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::db::now_iso;
use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClinicSettings {
    pub doctor_name: String,
    pub qualifications: String,
    pub registration_no: String,
    pub clinic_name: String,
    pub clinic_address: String,
    pub clinic_phone: String,
    pub paper_size: String,
    pub use_digital_header: bool,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
    pub updated_at: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateClinicSettings {
    pub doctor_name: String,
    pub qualifications: String,
    pub registration_no: String,
    pub clinic_name: String,
    pub clinic_address: String,
    pub clinic_phone: String,
    pub paper_size: String,
    pub use_digital_header: bool,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
}

#[tauri::command]
pub fn get_clinic_settings(db: State<Db>) -> Result<ClinicSettings, AppError> {
    db.with_conn(|conn| {
        conn.query_row(SELECT_SQL, [], map_settings)
            .optional()?
            .ok_or_else(|| AppError::not_found("clinic settings are missing"))
    })
}

#[tauri::command]
pub fn update_clinic_settings(
    db: State<Db>,
    input: UpdateClinicSettings,
) -> Result<ClinicSettings, AppError> {
    let paper_size = input.paper_size.trim().to_string();
    if paper_size != "A4" && paper_size != "A5" {
        return Err(AppError::validation("Paper size must be A4 or A5"));
    }
    validate_margins(
        &paper_size,
        input.margin_top_mm,
        input.margin_bottom_mm,
        input.margin_left_mm,
        input.margin_right_mm,
    )?;
    let updated_at = now_iso();
    let header: i64 = if input.use_digital_header { 1 } else { 0 };
    db.with_immediate(|tx| {
        let changed = tx.execute(
            "UPDATE clinic_settings
             SET doctor_name = ?1,
                 qualifications = ?2,
                 registration_no = ?3,
                 clinic_name = ?4,
                 clinic_address = ?5,
                 clinic_phone = ?6,
                 paper_size = ?7,
                 use_digital_header = ?8,
                 margin_top_mm = ?9,
                 margin_bottom_mm = ?10,
                 margin_left_mm = ?11,
                 margin_right_mm = ?12,
                 updated_at = ?13
             WHERE id = 1",
            params![
                input.doctor_name.trim(),
                input.qualifications.trim(),
                input.registration_no.trim(),
                input.clinic_name.trim(),
                input.clinic_address.trim(),
                input.clinic_phone.trim(),
                paper_size,
                header,
                input.margin_top_mm,
                input.margin_bottom_mm,
                input.margin_left_mm,
                input.margin_right_mm,
                updated_at,
            ],
        )?;
        if changed == 0 {
            return Err(AppError::not_found("clinic settings are missing"));
        }
        load_settings(tx)
    })
}

fn validate_margins(paper: &str, top: f64, bottom: f64, left: f64, right: f64) -> Result<(), AppError> {
    for (name, value) in [
        ("top", top),
        ("bottom", bottom),
        ("left", left),
        ("right", right),
    ] {
        if !value.is_finite() || value < 0.0 {
            return Err(AppError::validation(format!(
                "Margin {name} must be a finite number of millimetres, zero or greater"
            )));
        }
    }
    let (page_width, page_height) = match paper {
        "A4" => (210.0, 297.0),
        "A5" => (148.0, 210.0),
        _ => return Err(AppError::validation("Paper size must be A4 or A5")),
    };
    let width = page_width - left - right;
    let height = page_height - top - bottom;
    if width < 40.0 || height < 50.0 {
        return Err(AppError::validation(format!(
            "Margins leave {width:.1} mm by {height:.1} mm on {paper}. Printable width must be at least 40 mm and height at least 50 mm"
        )));
    }
    Ok(())
}

const SELECT_SQL: &str = "SELECT doctor_name, qualifications, registration_no, clinic_name, clinic_address, clinic_phone, paper_size, use_digital_header, margin_top_mm, margin_bottom_mm, margin_left_mm, margin_right_mm, updated_at FROM clinic_settings WHERE id = 1";

fn load_settings(tx: &Transaction) -> Result<ClinicSettings, AppError> {
    tx.query_row(SELECT_SQL, [], map_settings)
        .optional()?
        .ok_or_else(|| AppError::not_found("clinic settings are missing"))
}

fn map_settings(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClinicSettings> {
    let header: i64 = row.get(7)?;
    Ok(ClinicSettings {
        doctor_name: row.get(0)?,
        qualifications: row.get(1)?,
        registration_no: row.get(2)?,
        clinic_name: row.get(3)?,
        clinic_address: row.get(4)?,
        clinic_phone: row.get(5)?,
        paper_size: row.get(6)?,
        use_digital_header: header != 0,
        margin_top_mm: row.get(8)?,
        margin_bottom_mm: row.get(9)?,
        margin_left_mm: row.get(10)?,
        margin_right_mm: row.get(11)?,
        updated_at: row.get(12)?,
    })
}
