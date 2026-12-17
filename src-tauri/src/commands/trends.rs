use rusqlite::OptionalExtension;
use serde::Serialize;
use tauri::State;

use crate::error::AppError;
use crate::state::Db;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub visit_id: String,
    pub visit_date: String,
    pub value: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PatientTrends {
    pub fev1_pre: Vec<TrendPoint>,
    pub fev1_pct: Vec<TrendPoint>,
    pub fev1_post: Vec<TrendPoint>,
    pub pefr: Vec<TrendPoint>,
    pub spo2: Vec<TrendPoint>,
    pub o2_support_lpm: Vec<TrendPoint>,
    pub systolic: Vec<TrendPoint>,
    pub diastolic: Vec<TrendPoint>,
    pub weight: Vec<TrendPoint>,
}

#[tauri::command]
pub fn get_patient_trends(db: State<Db>, patient_id: String) -> Result<PatientTrends, AppError> {
    let patient_id = patient_id.trim().to_string();
    if patient_id.is_empty() {
        return Err(AppError::validation("Patient id is required"));
    }
    db.with_conn(|conn| {
        let exists: Option<i64> = conn
            .query_row("SELECT 1 FROM patients WHERE id = ?1", [&patient_id], |row| row.get(0))
            .optional()?;
        if exists.is_none() {
            return Err(AppError::not_found("Patient not found"));
        }
        let mut stmt = conn.prepare(
            "SELECT v.id, v.visit_date,
                    vv.bp_systolic, vv.bp_diastolic, vv.spo2_pct, vv.o2_support_lpm, vv.pefr_lpm, vv.weight_kg,
                    (SELECT pre_fev1_l FROM spirometry_records WHERE visit_id = v.id ORDER BY rowid DESC LIMIT 1),
                    (SELECT pre_fev1_pct_pred FROM spirometry_records WHERE visit_id = v.id ORDER BY rowid DESC LIMIT 1),
                    (SELECT post_fev1_l FROM spirometry_records WHERE visit_id = v.id ORDER BY rowid DESC LIMIT 1)
             FROM visits v
             LEFT JOIN visit_vitals vv ON vv.visit_id = v.id
             WHERE v.patient_id = ?1 AND v.status = 'finalized'
             ORDER BY v.visit_date ASC, v.created_at ASC",
        )?;
        let rows = stmt.query_map([&patient_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, Option<f64>>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<f64>>(7)?,
                row.get::<_, Option<f64>>(8)?,
                row.get::<_, Option<f64>>(9)?,
                row.get::<_, Option<f64>>(10)?,
            ))
        })?;
        let mut trends = PatientTrends {
            fev1_pre: Vec::new(),
            fev1_pct: Vec::new(),
            fev1_post: Vec::new(),
            pefr: Vec::new(),
            spo2: Vec::new(),
            o2_support_lpm: Vec::new(),
            systolic: Vec::new(),
            diastolic: Vec::new(),
            weight: Vec::new(),
        };
        for row in rows {
            let (id, date, systolic, diastolic, spo2, o2, pefr, weight, fev1, pct, post) = row?;
            push_f64(&mut trends.fev1_pre, &id, &date, fev1);
            push_f64(&mut trends.fev1_pct, &id, &date, pct);
            push_f64(&mut trends.fev1_post, &id, &date, post);
            push_i64(&mut trends.pefr, &id, &date, pefr);
            push_i64(&mut trends.spo2, &id, &date, spo2);
            push_f64(&mut trends.o2_support_lpm, &id, &date, o2);
            push_i64(&mut trends.systolic, &id, &date, systolic);
            push_i64(&mut trends.diastolic, &id, &date, diastolic);
            push_f64(&mut trends.weight, &id, &date, weight);
        }
        Ok(trends)
    })
}

fn push_f64(series: &mut Vec<TrendPoint>, visit_id: &str, visit_date: &str, value: Option<f64>) {
    if let Some(value) = value.filter(|number| number.is_finite()) {
        series.push(point(visit_id, visit_date, value));
    }
}

fn push_i64(series: &mut Vec<TrendPoint>, visit_id: &str, visit_date: &str, value: Option<i64>) {
    if let Some(value) = value {
        series.push(point(visit_id, visit_date, value as f64));
    }
}

fn point(visit_id: &str, visit_date: &str, value: f64) -> TrendPoint {
    TrendPoint {
        visit_id: visit_id.to_string(),
        visit_date: visit_date.to_string(),
        value,
    }
}
