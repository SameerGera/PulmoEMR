use tauri::{AppHandle, State};

use crate::commands::visits::{self, VisitAddendum, VisitBundle};
use crate::error::AppError;
use crate::paths;
use crate::pdf::{self, PrintModel};
use crate::state::Db;

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfFile {
    pub pdf_base64: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrintedPdf {
    pub path: String,
}

#[tauri::command]
pub async fn render_visit_pdf(db: State<'_, Db>, visit_id: String) -> Result<PdfFile, AppError> {
    let model = load_model(&db, visit_id)?;
    let bytes = tauri::async_runtime::spawn_blocking(move || pdf::render(&model))
        .await
        .map_err(|err| AppError::io(err.to_string()))??;
    Ok(PdfFile { pdf_base64: base64_encode(&bytes) })
}

#[tauri::command]
pub async fn print_visit_pdf(app: AppHandle, db: State<'_, Db>, visit_id: String) -> Result<PrintedPdf, AppError> {
    let visit_id = visit_id.trim().to_string();
    let model = load_model(&db, visit_id.clone())?;
    let bytes = tauri::async_runtime::spawn_blocking(move || pdf::render(&model))
        .await
        .map_err(|err| AppError::io(err.to_string()))??;
    let root = paths::clinic_root(&app)?;
    let cache = root.join("print-cache");
    std::fs::create_dir_all(&cache)?;
    let stamp = chrono::Utc::now().timestamp_millis();
    let path = cache.join(format!("{visit_id}_{stamp}.pdf"));
    std::fs::write(&path, bytes)?;
    Ok(PrintedPdf {
        path: path.to_string_lossy().to_string(),
    })
}

fn load_model(db: &Db, visit_id: String) -> Result<PrintModel, AppError> {
    let visit_id = visit_id.trim().to_string();
    if visit_id.is_empty() {
        return Err(AppError::validation("Visit id is required"));
    }
    db.with_conn(|conn| {
        let bundle = visits::load_bundle(conn, &visit_id)?;
        let addenda = visits::load_addenda(conn, &visit_id)?;
        let settings = conn.query_row(
            "SELECT doctor_name, qualifications, registration_no, clinic_name, clinic_address, clinic_phone,
                    paper_size, use_digital_header, margin_top_mm, margin_bottom_mm, margin_left_mm, margin_right_mm
             FROM clinic_settings WHERE id = 1",
            [],
            |row| {
                let header: i64 = row.get(7)?;
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    header != 0,
                    row.get::<_, f64>(8)?,
                    row.get::<_, f64>(9)?,
                    row.get::<_, f64>(10)?,
                    row.get::<_, f64>(11)?,
                ))
            },
        )?;
        Ok(model_from(bundle, addenda, settings))
    })
}

fn model_from(
    bundle: VisitBundle,
    addenda: Vec<VisitAddendum>,
    settings: (String, String, String, String, String, String, String, bool, f64, f64, f64, f64),
) -> PrintModel {
    PrintModel {
        doctor_name: settings.0,
        qualifications: settings.1,
        registration_no: settings.2,
        clinic_name: settings.3,
        clinic_address: settings.4,
        clinic_phone: settings.5,
        paper: settings.6,
        digital_header: settings.7,
        margin_top_mm: settings.8,
        margin_bottom_mm: settings.9,
        margin_left_mm: settings.10,
        margin_right_mm: settings.11,
        bundle,
        addenda,
    }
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
