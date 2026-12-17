use std::path::Path;

use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point};
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule};
use krilla::text::{Font, TextDirection};
use krilla::Document;
use krilla::num::NormalizedF32;

use crate::commands::visits::{PrescriptionItem, VisitAddendum, VisitBundle};
use crate::error::AppError;

const REGULAR: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/NotoSans-Bold.ttf");
const DEVANAGARI: &[u8] = include_bytes!("../../fonts/NotoSansDevanagari-Regular.ttf");

pub struct PrintModel {
    pub paper: String,
    pub digital_header: bool,
    pub margin_top_mm: f64,
    pub margin_bottom_mm: f64,
    pub margin_left_mm: f64,
    pub margin_right_mm: f64,
    pub doctor_name: String,
    pub qualifications: String,
    pub registration_no: String,
    pub clinic_name: String,
    pub clinic_address: String,
    pub clinic_phone: String,
    pub bundle: VisitBundle,
    pub addenda: Vec<VisitAddendum>,
}

struct Run {
    text: String,
    devanagari: bool,
}

struct DrawLine {
    runs: Vec<Run>,
    bold: bool,
    size: f32,
    indent: f32,
    rule: bool,
}

pub fn prune_print_cache(dir: &Path) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("pdf") {
            continue;
        }
        if let Err(err) = std::fs::remove_file(&path) {
            if err.raw_os_error() != Some(32) {
                let _ = err;
            }
        }
    }
}

pub fn render(model: &PrintModel) -> Result<Vec<u8>, AppError> {
    let regular = load_font(REGULAR)?;
    let bold = load_font(BOLD)?;
    let devanagari = load_font(DEVANAGARI)?;
    let (page_w, page_h, body_size) = if model.paper == "A5" {
        (419.53, 595.28, 9.0)
    } else {
        (595.28, 841.89, 10.0)
    };
    let left = mm(model.margin_left_mm);
    let right = mm(model.margin_right_mm);
    let top = mm(model.margin_top_mm);
    let bottom = mm(model.margin_bottom_mm);
    let width = (page_w - left - right).max(40.0);
    let mut lines = Vec::new();
    if model.digital_header {
        push_text(&mut lines, &model.doctor_name, true, body_size + 1.0, 0.0, width);
        push_text(&mut lines, &model.qualifications, false, body_size, 0.0, width);
        push_text(&mut lines, &format!("Reg. {}", model.registration_no), false, body_size, 0.0, width);
        push_text(&mut lines, &model.clinic_name, true, body_size, 0.0, width);
        push_text(&mut lines, &model.clinic_address, false, body_size, 0.0, width);
        push_text(&mut lines, &model.clinic_phone, false, body_size, 0.0, width);
        lines.push(DrawLine { runs: Vec::new(), bold: false, size: body_size, indent: 0.0, rule: true });
    }
    let patient = &model.bundle.patient;
    let visit = &model.bundle.visit;
    let patient_line = format!(
        "{}  {}  {}  {}",
        patient.full_name,
        patient.uhid,
        age_sex(patient.age_years, patient.dob.as_deref(), &patient.sex),
        date_label(&visit.visit_date)
    );
    push_text(&mut lines, &patient_line, true, body_size, 0.0, width);
    push_text(&mut lines, &format!("Allergies: {}", blank(&patient.allergies_text)), false, body_size, 0.0, width);
    if !visit.chief_complaints.is_empty() {
        push_text(&mut lines, "Complaints", true, body_size, 0.0, width);
        for complaint in &visit.chief_complaints {
            let mut text = complaint.symptom.clone();
            if !complaint.duration.is_empty() {
                text.push_str(&format!(" ({})", complaint.duration));
            }
            if !complaint.notes.is_empty() {
                text.push_str(&format!(" — {}", complaint.notes));
            }
            push_text(&mut lines, &text, false, body_size, 8.0, width);
        }
    }
    push_text(&mut lines, &vitals_line(&model.bundle), false, body_size, 0.0, width);
    if !visit.general_exam_text.trim().is_empty() {
        push_text(&mut lines, &visit.general_exam_text, false, body_size, 0.0, width);
    }
    push_text(&mut lines, &exam_line(visit), false, body_size, 0.0, width);
    if !visit.diagnoses.is_empty() {
        push_text(&mut lines, "Diagnosis", true, body_size, 0.0, width);
        for diagnosis in &visit.diagnoses {
            let mark = if diagnosis.is_primary { "*" } else { "-" };
            let code = diagnosis.icd10_code.as_deref().unwrap_or("");
            let text = if code.is_empty() {
                format!("{mark} {}", diagnosis.label)
            } else {
                format!("{mark} {} ({code})", diagnosis.label)
            };
            push_text(&mut lines, &text, false, body_size, 8.0, width);
        }
    }
    if !model.bundle.items.is_empty() {
        push_text(&mut lines, "Rx", true, body_size, 0.0, width);
        for (index, item) in model.bundle.items.iter().enumerate() {
            push_text(&mut lines, &rx_line(index + 1, item), false, body_size, 8.0, width);
            for step in &item.taper_steps {
                push_text(
                    &mut lines,
                    &format!("{} for {} days", step.dose_text, step.duration_days),
                    false,
                    body_size,
                    20.0,
                    width,
                );
            }
        }
    }
    if !visit.advice_text.trim().is_empty() {
        push_text(&mut lines, "Advice", true, body_size, 0.0, width);
        push_text(&mut lines, &visit.advice_text, false, body_size, 8.0, width);
    }
    if !visit.lab_orders.is_empty() {
        push_text(&mut lines, "Labs", true, body_size, 0.0, width);
        for lab in &visit.lab_orders {
            let text = if lab.notes.is_empty() { lab.test_name.clone() } else { format!("{} — {}", lab.test_name, lab.notes) };
            push_text(&mut lines, &text, false, body_size, 8.0, width);
        }
    }
    if visit.follow_up_date.is_some() || !visit.follow_up_notes.trim().is_empty() {
        let when = visit.follow_up_date.clone().unwrap_or_default();
        push_text(&mut lines, &format!("Follow-up {when} {}", visit.follow_up_notes), false, body_size, 0.0, width);
    }
    if !model.addenda.is_empty() {
        push_text(&mut lines, "Addenda", true, body_size, 0.0, width);
        for note in &model.addenda {
            push_text(&mut lines, &format!("{}  {}", date_label(&note.created_at), note.note), false, body_size, 8.0, width);
        }
    }

    let mut document = Document::new();
    let settings = PageSettings::from_wh(page_w, page_h).ok_or_else(|| AppError::io("invalid page size"))?;
    let line_gap = |size: f32| size * 1.35;
    let mut index = 0;
    let mut page_no = 0;
    while index < lines.len() {
        let mut page = document.start_page_with(settings.clone());
        let mut surface = page.surface();
        let fill = Fill {
            paint: rgb::Color::new(15, 23, 42).into(),
            opacity: NormalizedF32::ONE,
            rule: FillRule::NonZero,
        };
        surface.set_fill(Some(fill));
        let mut y = top;
        if page_no > 0 {
            let repeat = DrawLine {
                runs: split_runs(&patient_line),
                bold: true,
                size: body_size,
                indent: 0.0,
                rule: false,
            };
            draw_line(&mut surface, &repeat, left, y, width, &regular, &bold, &devanagari);
            y += line_gap(body_size);
        }
        while index < lines.len() {
            let gap = if lines[index].rule { 8.0 } else { line_gap(lines[index].size) };
            if y + gap > page_h - bottom && y > top + 4.0 {
                break;
            }
            draw_line(&mut surface, &lines[index], left, y, width, &regular, &bold, &devanagari);
            y += gap;
            index += 1;
        }
        surface.finish();
        page.finish();
        page_no += 1;
        if page_no > 20 {
            return Err(AppError::validation("Prescription is too long to print"));
        }
    }
    document.finish().map_err(|err| AppError::io(err.to_string()))
}

fn draw_line(
    surface: &mut krilla::surface::Surface,
    line: &DrawLine,
    left: f32,
    y: f32,
    width: f32,
    regular: &Font,
    bold: &Font,
    devanagari: &Font,
) {
    if line.rule {
        let mut path = PathBuilder::new();
        path.move_to(left, y + 3.0);
        path.line_to(left + width, y + 3.0);
        path.line_to(left + width, y + 3.7);
        path.line_to(left, y + 3.7);
        path.close();
        if let Some(path) = path.finish() {
            surface.draw_path(&path);
        }
        return;
    }
    let mut x = left + line.indent;
    let baseline = y + line.size;
    for run in &line.runs {
        if run.text.is_empty() {
            continue;
        }
        let font = if run.devanagari {
            devanagari.clone()
        } else if line.bold {
            bold.clone()
        } else {
            regular.clone()
        };
        surface.draw_text(Point::from_xy(x, baseline), font, line.size, &run.text, false, TextDirection::Auto);
        x += text_width(&run.text, line.size, run.devanagari);
    }
}

fn push_text(lines: &mut Vec<DrawLine>, text: &str, bold: bool, size: f32, indent: f32, width: f32) {
    for paragraph in text.split('\n') {
        let available = (width - indent).max(20.0);
        for wrapped in wrap_paragraph(paragraph, size, available) {
            lines.push(DrawLine {
                runs: split_runs(&wrapped),
                bold,
                size,
                indent,
                rule: false,
            });
        }
    }
}

fn wrap_paragraph(text: &str, size: f32, width: f32) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in trimmed.split_whitespace() {
        let candidate = if current.is_empty() { word.to_string() } else { format!("{current} {word}") };
        if text_width(&candidate, size, false) <= width || current.is_empty() {
            if text_width(word, size, false) > width && current.is_empty() {
                lines.push(word.to_string());
            } else {
                current = candidate;
            }
        } else {
            lines.push(current);
            current = word.to_string();
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    if lines.is_empty() { vec![String::new()] } else { lines }
}

fn split_runs(text: &str) -> Vec<Run> {
    let mut runs = Vec::new();
    let mut current = String::new();
    let mut devanagari = false;
    let mut started = false;
    for ch in text.chars() {
        let next = is_devanagari(ch) || (started && devanagari && (ch == '\u{200C}' || ch == '\u{200D}'));
        if started && next != devanagari && ch != '\u{200C}' && ch != '\u{200D}' {
            runs.push(Run { text: current, devanagari });
            current = String::new();
        }
        if !started {
            devanagari = is_devanagari(ch);
            started = true;
        } else if next != devanagari && ch != '\u{200C}' && ch != '\u{200D}' {
            devanagari = next;
        }
        current.push(ch);
    }
    if !current.is_empty() {
        runs.push(Run { text: current, devanagari });
    }
    runs
}

fn is_devanagari(ch: char) -> bool {
    let code = ch as u32;
    (0x0900..=0x097F).contains(&code) || (0xA8E0..=0xA8FF).contains(&code)
}

fn text_width(text: &str, size: f32, devanagari: bool) -> f32 {
    text.chars()
        .map(|ch| {
            if ch == ' ' {
                size * 0.28
            } else if devanagari || is_devanagari(ch) {
                size * 0.95
            } else {
                size * 0.5
            }
        })
        .sum()
}

fn load_font(bytes: &[u8]) -> Result<Font, AppError> {
    Font::new(bytes.to_vec().into(), 0).ok_or_else(|| AppError::io("embedded font could not be read"))
}

fn mm(value: f64) -> f32 {
    (value as f32) * 72.0 / 25.4
}

fn blank(value: &str) -> &str {
    if value.trim().is_empty() { "None recorded" } else { value }
}

fn date_label(value: &str) -> String {
    value.replace('T', " ").replace('Z', "")
}

fn age_sex(age: Option<i64>, dob: Option<&str>, sex: &str) -> String {
    match age {
        Some(0) if dob.is_none() => sex.to_string(),
        Some(years) => format!("{years}/{sex}"),
        None => sex.to_string(),
    }
}

fn vitals_line(bundle: &VisitBundle) -> String {
    let vitals = &bundle.vitals;
    let mut parts = Vec::new();
    if let (Some(sys), Some(dia)) = (vitals.bp_systolic, vitals.bp_diastolic) {
        parts.push(format!("BP {sys}/{dia}"));
    }
    if let Some(pulse) = vitals.pulse_bpm {
        parts.push(format!("P {pulse}"));
    }
    if let Some(temp) = vitals.temp_f {
        parts.push(format!("T {temp}°F"));
    }
    if let Some(spo2) = vitals.spo2_pct {
        parts.push(format!("SpO2 {spo2}%"));
    }
    if vitals.o2_support_lpm > 0.0 {
        parts.push(format!("O2 {} L/min", vitals.o2_support_lpm));
    } else {
        parts.push("Room air".to_string());
    }
    if let Some(rate) = vitals.resp_rate {
        parts.push(format!("RR {rate}"));
    }
    if let Some(pefr) = vitals.pefr_lpm {
        parts.push(format!("PEFR {pefr}"));
    }
    if let Some(score) = vitals.act_or_cat_score {
        let kind = vitals.score_type.clone().unwrap_or_default();
        parts.push(format!("{kind} {score}"));
    }
    if parts.is_empty() { "Vitals not recorded".to_string() } else { parts.join("  ") }
}

fn exam_line(visit: &crate::commands::visits::Visit) -> String {
    let exam = &visit.respiratory_exam;
    let mut parts = vec![format!("Air entry {}", exam.air_entry)];
    for (name, zone) in [
        ("RUL", &exam.rul),
        ("RML", &exam.rml),
        ("RLL", &exam.rll),
        ("LUL", &exam.lul),
        ("Lingular", &exam.lingular),
        ("LLL", &exam.lll),
    ] {
        if zone.breath_sounds != "vesicular" || zone.added != "none" || !zone.note.trim().is_empty() {
            let note = if zone.note.trim().is_empty() { String::new() } else { format!(" ({})", zone.note.trim()) };
            parts.push(format!("{name} {} {}{note}", zone.breath_sounds, zone.added));
        }
    }
    parts.join(". ")
}

fn rx_line(index: usize, item: &PrescriptionItem) -> String {
    let mut text = format!(
        "{index}. {} {} {} {}",
        item.brand_name, item.strength, item.formulation, item.generic_salt
    );
    if !item.dosage_pattern.is_empty() {
        text.push_str(&format!(" — {}", item.dosage_pattern));
    }
    if !item.timing.is_empty() {
        text.push_str(&format!(" {}", item.timing));
    }
    if let Some(days) = item.duration_days {
        text.push_str(&format!(" x {days}d"));
    }
    if !item.device_instruction.is_empty() {
        text.push_str(&format!(" ({})", item.device_instruction));
    }
    text
}
