use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime};
use krilla::color::rgb;
use krilla::geom::{PathBuilder, Point};
use krilla::num::NormalizedF32;
use krilla::page::PageSettings;
use krilla::paint::{Fill, FillRule};
use krilla::text::{Font, TextDirection};
use krilla::Document;

use crate::commands::visits::{PrescriptionItem, VisitAddendum, VisitBundle};
use crate::error::AppError;

const REGULAR: &[u8] = include_bytes!("../../fonts/NotoSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../fonts/NotoSans-Bold.ttf");
const DEVANAGARI: &[u8] = include_bytes!("../../fonts/NotoSansDevanagari-Regular.ttf");

const INK: (u8, u8, u8) = (15, 23, 42);
const MUTED: (u8, u8, u8) = (100, 116, 139);
const ROSE: (u8, u8, u8) = (159, 18, 57);
const RULE: (u8, u8, u8) = (203, 213, 225);
const HAIRLINE: (u8, u8, u8) = (226, 232, 240);
const HEADER_FILL: (u8, u8, u8) = (241, 245, 249);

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

#[derive(Clone)]
struct TextLine {
    text: String,
    bold: bool,
    size: f32,
    color: (u8, u8, u8),
    indent: f32,
}

enum Piece {
    Gap(f32),
    Text(TextLine),
    Rule { color: (u8, u8, u8), weight: f32 },
    Banner {
        name: String,
        meta: String,
        date: String,
        time: String,
    },
    Vitals(Vec<String>),
    RxHeader,
    RxRow {
        index: usize,
        medicine: Vec<TextLine>,
        dosage: Vec<TextLine>,
        duration: Vec<TextLine>,
    },
    Signature { doctor: String },
}

struct Group {
    pieces: Vec<Piece>,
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
    let footer = 14.0;
    let content_bottom = page_h - bottom - footer;
    let groups = build_groups(model, width, body_size);
    let pages = paginate(&groups, top, content_bottom, body_size);
    let page_count = pages.len().max(1);
    let stamp = visit_stamp(model);
    let repeat = format!(
        "{} ({}) — {}",
        title_case(&model.bundle.patient.full_name),
        model.bundle.patient.uhid,
        stamp.date
    );

    let mut document = Document::new();
    let settings = PageSettings::from_wh(page_w, page_h).ok_or_else(|| AppError::io("invalid page size"))?;
    for (page_index, page_groups) in pages.iter().enumerate() {
        let mut page = document.start_page_with(settings.clone());
        let mut surface = page.surface();
        let mut y = top;
        if page_index > 0 {
            draw_text_line(
                &mut surface,
                &TextLine {
                    text: repeat.clone(),
                    bold: true,
                    size: 8.5,
                    color: INK,
                    indent: 0.0,
                },
                left,
                y,
                width,
                false,
                &regular,
                &bold,
                &devanagari,
            );
            y += 14.0;
        }
        for group in page_groups {
            for piece in &groups[*group].pieces {
                y = draw_piece(
                    &mut surface,
                    piece,
                    left,
                    y,
                    width,
                    &regular,
                    &bold,
                    &devanagari,
                );
            }
        }
        let page_label = format!("Page {} of {}", page_index + 1, page_count);
        let label_w = text_width(&page_label, 8.0, false);
        draw_text_line(
            &mut surface,
            &TextLine {
                text: page_label,
                bold: false,
                size: 8.0,
                color: MUTED,
                indent: 0.0,
            },
            left + width - label_w,
            page_h - bottom - 10.0,
            label_w + 2.0,
            false,
            &regular,
            &bold,
            &devanagari,
        );
        surface.finish();
        page.finish();
        if page_index + 1 > 20 {
            return Err(AppError::validation("Prescription is too long to print"));
        }
    }
    document.finish().map_err(|err| AppError::io(err.to_string()))
}

fn build_groups(model: &PrintModel, width: f32, body_size: f32) -> Vec<Group> {
    let mut groups = Vec::new();
    if model.digital_header {
        let mut pieces = Vec::new();
        push_wrapped(&mut pieces, &model.doctor_name, true, body_size + 1.0, INK, 0.0, width);
        push_wrapped(&mut pieces, &model.qualifications, false, body_size, INK, 0.0, width);
        if !model.registration_no.trim().is_empty() {
            push_wrapped(
                &mut pieces,
                &format!("Reg. {}", model.registration_no),
                false,
                body_size,
                INK,
                0.0,
                width,
            );
        }
        push_wrapped(&mut pieces, &model.clinic_name, true, body_size, INK, 0.0, width);
        push_wrapped(&mut pieces, &model.clinic_address, false, body_size, INK, 0.0, width);
        push_wrapped(&mut pieces, &model.clinic_phone, false, body_size, INK, 0.0, width);
        pieces.push(Piece::Gap(4.0));
        pieces.push(Piece::Rule { color: RULE, weight: 0.5 });
        groups.push(Group { pieces });
    }

    let patient = &model.bundle.patient;
    let visit = &model.bundle.visit;
    let stamp = visit_stamp(model);
    groups.push(Group {
        pieces: vec![
            Piece::Gap(6.0),
            Piece::Rule { color: RULE, weight: 0.5 },
            Piece::Gap(8.0),
            Piece::Banner {
                name: title_case(&patient.full_name),
                meta: format!("{}    UHID: {}", age_sex(patient.age_years, patient.dob.as_deref(), &patient.sex), patient.uhid),
                date: format!("Date: {}", stamp.date),
                time: format!("Time: {}", stamp.time),
            },
            Piece::Gap(8.0),
            Piece::Rule { color: RULE, weight: 0.5 },
            Piece::Gap(6.0),
        ],
    });

    let allergies = patient.allergies_text.trim();
    let allergy_recorded = !allergies.is_empty() && !allergies.eq_ignore_ascii_case("none") && !allergies.eq_ignore_ascii_case("nil");
    groups.push(Group {
        pieces: {
            let mut pieces = Vec::new();
            push_wrapped(
                &mut pieces,
                &format!("Allergies: {}", if allergy_recorded { allergies } else { "None recorded" }),
                allergy_recorded,
                8.5,
                if allergy_recorded { ROSE } else { MUTED },
                0.0,
                width,
            );
            pieces
        },
    });

    let vitals = vital_parts(&model.bundle);
    if !vitals.is_empty() {
        groups.push(Group {
            pieces: vec![Piece::Gap(10.0), Piece::Vitals(vitals), Piece::Gap(10.0)],
        });
    } else {
        groups.push(Group { pieces: vec![Piece::Gap(8.0)] });
    }

    if !visit.chief_complaints.is_empty() {
        let mut pieces = vec![Piece::Gap(8.0)];
        push_wrapped(&mut pieces, "Chief Complaints", true, body_size, INK, 0.0, width);
        pieces.push(Piece::Gap(3.0));
        for complaint in &visit.chief_complaints {
            let mut text = complaint.symptom.clone();
            if !complaint.duration.is_empty() {
                text.push_str(&format!(" ({})", complaint.duration));
            }
            if !complaint.notes.is_empty() {
                text.push_str(&format!(" — {}", complaint.notes));
            }
            push_wrapped(&mut pieces, &text, false, body_size, INK, 8.0, width);
        }
        groups.push(Group { pieces });
    }

    if !visit.general_exam_text.trim().is_empty() {
        let mut pieces = vec![Piece::Gap(8.0)];
        push_wrapped(&mut pieces, "General Exam", true, body_size, INK, 0.0, width);
        pieces.push(Piece::Gap(3.0));
        push_wrapped(&mut pieces, visit.general_exam_text.trim(), false, body_size, INK, 0.0, width);
        groups.push(Group { pieces });
    }

    if !visit.diagnoses.is_empty() {
        let mut pieces = vec![Piece::Gap(8.0)];
        push_wrapped(&mut pieces, "Diagnosis", true, body_size, INK, 0.0, width);
        pieces.push(Piece::Gap(3.0));
        for diagnosis in &visit.diagnoses {
            let code = diagnosis.icd10_code.as_deref().unwrap_or("");
            let text = if code.is_empty() {
                diagnosis.label.clone()
            } else {
                format!("{} ({code})", diagnosis.label)
            };
            push_wrapped(&mut pieces, &text, diagnosis.is_primary, body_size, INK, 8.0, width);
        }
        groups.push(Group { pieces });
    }

    if !model.bundle.items.is_empty() {
        groups.push(Group {
            pieces: vec![Piece::Gap(10.0), Piece::RxHeader],
        });
        let cols = rx_cols(width);
        for (index, item) in model.bundle.items.iter().enumerate() {
            groups.push(Group {
                pieces: vec![rx_row(index + 1, item, cols)],
            });
        }
    }

    let mut close = Vec::new();
    if !visit.advice_text.trim().is_empty() || !visit.lab_orders.is_empty() || visit.follow_up_date.is_some() || !visit.follow_up_notes.trim().is_empty() {
        close.push(Piece::Gap(12.0));
    }
    if !visit.advice_text.trim().is_empty() {
        push_wrapped(&mut close, "Advice", true, body_size, INK, 0.0, width);
        close.push(Piece::Gap(3.0));
        push_wrapped(&mut close, visit.advice_text.trim(), false, body_size, INK, 0.0, width);
    }
    if !visit.lab_orders.is_empty() {
        close.push(Piece::Gap(8.0));
        push_wrapped(&mut close, "Investigations", true, body_size, INK, 0.0, width);
        close.push(Piece::Gap(3.0));
        for lab in &visit.lab_orders {
            let text = if lab.notes.is_empty() {
                lab.test_name.clone()
            } else {
                format!("{} — {}", lab.test_name, lab.notes)
            };
            push_wrapped(&mut close, &text, false, body_size, INK, 8.0, width);
        }
    }
    if let Some(date) = visit.follow_up_date.as_deref() {
        close.push(Piece::Gap(8.0));
        push_wrapped(
            &mut close,
            &format!("Next Follow-up: {}", format_date_only(date)),
            true,
            body_size,
            INK,
            0.0,
            width,
        );
        if !visit.follow_up_notes.trim().is_empty() {
            push_wrapped(&mut close, visit.follow_up_notes.trim(), false, body_size, INK, 0.0, width);
        }
    } else if !visit.follow_up_notes.trim().is_empty() {
        close.push(Piece::Gap(8.0));
        push_wrapped(&mut close, "Follow-up", true, body_size, INK, 0.0, width);
        push_wrapped(&mut close, visit.follow_up_notes.trim(), false, body_size, INK, 0.0, width);
    }
    if !model.addenda.is_empty() {
        close.push(Piece::Gap(8.0));
        push_wrapped(&mut close, "Addenda", true, body_size, INK, 0.0, width);
        for note in &model.addenda {
            let stamp = format_stamp(&note.created_at);
            push_wrapped(
                &mut close,
                &format!("{}  {}", stamp.date, note.note),
                false,
                body_size,
                INK,
                8.0,
                width,
            );
        }
    }
    close.push(Piece::Gap(16.0));
    close.push(Piece::Signature {
        doctor: if model.doctor_name.trim().is_empty() {
            "Signature".to_string()
        } else {
            model.doctor_name.clone()
        },
    });
    groups.push(Group { pieces: close });
    groups
}

fn paginate(groups: &[Group], top: f32, content_bottom: f32, body_size: f32) -> Vec<Vec<usize>> {
    let mut pages: Vec<Vec<usize>> = vec![Vec::new()];
    let mut y = top;
    let page_header = 14.0;
    for (index, group) in groups.iter().enumerate() {
        let height = group_height(group, body_size);
        let page_no = pages.len();
        let start_y = if page_no > 1 && pages[page_no - 1].is_empty() {
            top + page_header
        } else {
            y
        };
        if start_y + height > content_bottom && !pages[page_no - 1].is_empty() {
            pages.push(Vec::new());
            y = top + page_header;
        } else if pages[page_no - 1].is_empty() && page_no > 1 {
            y = top + page_header;
        }
        pages.last_mut().map(|page| page.push(index));
        y += height;
    }
    if pages.last().is_some_and(|page| page.is_empty()) {
        pages.pop();
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

fn group_height(group: &Group, body_size: f32) -> f32 {
    group.pieces.iter().map(|piece| piece_height(piece, body_size)).sum()
}

fn piece_height(piece: &Piece, _body_size: f32) -> f32 {
    match piece {
        Piece::Gap(gap) => *gap,
        Piece::Text(line) => line.size * 1.35,
        Piece::Rule { weight, .. } => weight + 2.0,
        Piece::Banner { .. } => 32.0,
        Piece::Vitals(_) => 16.0,
        Piece::RxHeader => 18.0,
        Piece::RxRow { medicine, dosage, duration, .. } => {
            let lines = medicine.len().max(dosage.len()).max(duration.len()).max(1);
            let text_h: f32 = medicine.iter().map(|line| line.size * 1.3).sum::<f32>().max(lines as f32 * 11.0);
            text_h + 12.0
        }
        Piece::Signature { .. } => 36.0,
    }
}

fn draw_piece(
    surface: &mut krilla::surface::Surface,
    piece: &Piece,
    left: f32,
    y: f32,
    width: f32,
    regular: &Font,
    bold: &Font,
    devanagari: &Font,
) -> f32 {
    match piece {
        Piece::Gap(gap) => y + gap,
        Piece::Text(line) => {
            draw_text_line(surface, line, left, y, width, false, regular, bold, devanagari);
            y + line.size * 1.35
        }
        Piece::Rule { color, weight } => {
            fill_rect(surface, left, y + 1.0, width, *weight, *color);
            y + weight + 2.0
        }
        Piece::Banner { name, meta, date, time } => {
            draw_text_line(
                surface,
                &TextLine { text: name.clone(), bold: true, size: 11.0, color: INK, indent: 0.0 },
                left,
                y,
                width * 0.62,
                false,
                regular,
                bold,
                devanagari,
            );
            draw_text_line(
                surface,
                &TextLine { text: meta.clone(), bold: false, size: 8.5, color: MUTED, indent: 0.0 },
                left,
                y + 14.0,
                width * 0.62,
                false,
                regular,
                bold,
                devanagari,
            );
            let date_w = text_width(date, 8.5, false);
            let time_w = text_width(time, 8.5, false);
            draw_text_line(
                surface,
                &TextLine { text: date.clone(), bold: false, size: 8.5, color: INK, indent: 0.0 },
                left + width - date_w,
                y,
                date_w + 2.0,
                false,
                regular,
                bold,
                devanagari,
            );
            draw_text_line(
                surface,
                &TextLine { text: time.clone(), bold: false, size: 8.5, color: INK, indent: 0.0 },
                left + width - time_w,
                y + 14.0,
                time_w + 2.0,
                false,
                regular,
                bold,
                devanagari,
            );
            y + 32.0
        }
        Piece::Vitals(parts) => {
            let mut x = left;
            for (index, part) in parts.iter().enumerate() {
                if index > 0 {
                    fill_rect(surface, x, y + 2.0, 0.6, 11.0, RULE);
                    x += 8.0;
                }
                let line = TextLine { text: part.clone(), bold: false, size: 9.0, color: INK, indent: 0.0 };
                draw_text_line(surface, &line, x, y, width, false, regular, bold, devanagari);
                x += text_width(part, 9.0, false) + 8.0;
            }
            y + 16.0
        }
        Piece::RxHeader => {
            fill_rect(surface, left, y, width, 16.0, HEADER_FILL);
            fill_rect(surface, left, y, width, 0.5, RULE);
            fill_rect(surface, left, y + 15.5, width, 0.5, RULE);
            let cols = rx_cols(width);
            let labels = [("#", cols.0), ("Medicine", cols.1), ("Dosage / Timing", cols.2), ("Duration", cols.3)];
            let mut x = left;
            for (label, col_w) in labels {
                draw_text_line(
                    surface,
                    &TextLine { text: label.to_string(), bold: true, size: 8.0, color: INK, indent: 3.0 },
                    x,
                    y + 3.0,
                    col_w,
                    false,
                    regular,
                    bold,
                    devanagari,
                );
                x += col_w;
            }
            y + 18.0
        }
        Piece::RxRow { index, medicine, dosage, duration } => {
            let cols = rx_cols(width);
            let height = piece_height(piece, 10.0);
            let mut x = left;
            draw_text_line(
                surface,
                &TextLine { text: index.to_string(), bold: false, size: 9.0, color: INK, indent: 3.0 },
                x,
                y + 4.0,
                cols.0,
                false,
                regular,
                bold,
                devanagari,
            );
            x += cols.0;
            let mut my = y + 4.0;
            for line in medicine {
                draw_text_line(surface, line, x, my, cols.1 - 4.0, false, regular, bold, devanagari);
                my += line.size * 1.3;
            }
            x += cols.1;
            let mut dy = y + 4.0;
            for line in dosage {
                draw_text_line(surface, line, x, dy, cols.2 - 4.0, false, regular, bold, devanagari);
                dy += line.size * 1.3;
            }
            x += cols.2;
            let mut uy = y + 4.0;
            for line in duration {
                draw_text_line(surface, line, x, uy, cols.3 - 4.0, false, regular, bold, devanagari);
                uy += line.size * 1.3;
            }
            fill_rect(surface, left, y + height - 1.0, width, 0.4, HAIRLINE);
            y + height
        }
        Piece::Signature { doctor } => {
            let label_w = text_width(doctor, 8.5, false).max(90.0);
            let x = left + width - label_w;
            fill_rect(surface, x, y + 16.0, label_w, 0.5, RULE);
            draw_text_line(
                surface,
                &TextLine { text: doctor.clone(), bold: false, size: 8.5, color: INK, indent: 0.0 },
                x,
                y + 18.0,
                label_w + 4.0,
                false,
                regular,
                bold,
                devanagari,
            );
            y + 36.0
        }
    }
}

fn rx_cols(width: f32) -> (f32, f32, f32, f32) {
    (width * 0.06, width * 0.46, width * 0.28, width * 0.20)
}

fn rx_row(index: usize, item: &PrescriptionItem, cols: (f32, f32, f32, f32)) -> Piece {
    let mut medicine = Vec::new();
    let title = format!(
        "{} {} {}",
        item.formulation.trim(),
        item.brand_name.trim(),
        item.strength.trim()
    )
    .split_whitespace()
    .collect::<Vec<_>>()
    .join(" ");
    for wrapped in wrap_paragraph(&title, 9.5, (cols.1 - 8.0).max(20.0)) {
        medicine.push(TextLine { text: wrapped, bold: true, size: 9.5, color: INK, indent: 3.0 });
    }
    if !item.generic_salt.trim().is_empty() {
        for wrapped in wrap_paragraph(&item.generic_salt.trim().to_uppercase(), 7.5, (cols.1 - 8.0).max(20.0)) {
            medicine.push(TextLine { text: wrapped, bold: false, size: 7.5, color: MUTED, indent: 3.0 });
        }
    }
    if !item.device_instruction.trim().is_empty() {
        let instruction = format!("Instructions: {}", item.device_instruction.trim());
        for wrapped in wrap_paragraph(&instruction, 8.0, (cols.1 - 14.0).max(20.0)) {
            medicine.push(TextLine { text: wrapped, bold: false, size: 8.0, color: MUTED, indent: 10.0 });
        }
    }
    for step in &item.taper_steps {
        let text = format!("• {} × {} days", step.dose_text.trim(), step.duration_days);
        for wrapped in wrap_paragraph(&text, 8.0, (cols.1 - 14.0).max(20.0)) {
            medicine.push(TextLine { text: wrapped, bold: false, size: 8.0, color: INK, indent: 10.0 });
        }
    }
    let mut dose_bits = Vec::new();
    if !item.dosage_pattern.trim().is_empty() {
        dose_bits.push(item.dosage_pattern.trim().to_string());
    }
    if !item.timing.trim().is_empty() {
        dose_bits.push(item.timing.trim().to_string());
    }
    let dose_text = if dose_bits.is_empty() { "—".to_string() } else { dose_bits.join(" · ") };
    let dosage = wrap_paragraph(&dose_text, 8.5, (cols.2 - 8.0).max(20.0))
        .into_iter()
        .map(|text| TextLine { text, bold: false, size: 8.5, color: INK, indent: 3.0 })
        .collect();
    let duration_text = duration_label(item);
    let duration = wrap_paragraph(&duration_text, 8.5, (cols.3 - 8.0).max(20.0))
        .into_iter()
        .map(|text| TextLine { text, bold: false, size: 8.5, color: INK, indent: 3.0 })
        .collect();
    Piece::RxRow { index, medicine, dosage, duration }
}

fn duration_label(item: &PrescriptionItem) -> String {
    if let Some(days) = item.duration_days {
        if days == 1 {
            "1 day".to_string()
        } else {
            format!("{days} days")
        }
    } else if item.timing.to_ascii_uppercase().contains("SOS") || item.dosage_pattern.to_ascii_uppercase().contains("SOS") {
        "SOS".to_string()
    } else {
        "As directed".to_string()
    }
}

fn push_wrapped(pieces: &mut Vec<Piece>, text: &str, bold: bool, size: f32, color: (u8, u8, u8), indent: f32, width: f32) {
    if text.trim().is_empty() {
        return;
    }
    for paragraph in text.split('\n') {
        let available = (width - indent).max(20.0);
        for wrapped in wrap_paragraph(paragraph, size, available) {
            pieces.push(Piece::Text(TextLine { text: wrapped, bold, size, color, indent }));
        }
    }
}

fn draw_text_line(
    surface: &mut krilla::surface::Surface,
    line: &TextLine,
    left: f32,
    y: f32,
    width: f32,
    _right: bool,
    regular: &Font,
    bold: &Font,
    devanagari: &Font,
) {
    set_fill(surface, line.color);
    let mut x = left + line.indent;
    let baseline = y + line.size;
    let max_x = left + width;
    for run in split_runs(&line.text) {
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
        if x > max_x {
            break;
        }
        surface.draw_text(Point::from_xy(x, baseline), font, line.size, &run.text, false, TextDirection::Auto);
        x += text_width(&run.text, line.size, run.devanagari);
    }
}

fn fill_rect(surface: &mut krilla::surface::Surface, x: f32, y: f32, w: f32, h: f32, color: (u8, u8, u8)) {
    set_fill(surface, color);
    let mut path = PathBuilder::new();
    path.move_to(x, y);
    path.line_to(x + w, y);
    path.line_to(x + w, y + h);
    path.line_to(x, y + h);
    path.close();
    if let Some(path) = path.finish() {
        surface.draw_path(&path);
    }
}

fn set_fill(surface: &mut krilla::surface::Surface, color: (u8, u8, u8)) {
    surface.set_fill(Some(Fill {
        paint: rgb::Color::new(color.0, color.1, color.2).into(),
        opacity: NormalizedF32::ONE,
        rule: FillRule::NonZero,
    }));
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

struct Stamp {
    date: String,
    time: String,
}

fn visit_stamp(model: &PrintModel) -> Stamp {
    let visit = &model.bundle.visit;
    let raw = visit
        .finalized_at
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(visit.created_at.as_str());
    let stamp = format_stamp(raw);
    if stamp.date.is_empty() {
        format_stamp(&visit.visit_date)
    } else {
        stamp
    }
}

fn format_stamp(value: &str) -> Stamp {
    if let Some(local) = parse_local(value) {
        return Stamp {
            date: local.format("%d %b %Y").to_string(),
            time: local.format("%I:%M %p").to_string(),
        };
    }
    Stamp {
        date: format_date_only(value),
        time: String::new(),
    }
}

fn parse_local(value: &str) -> Option<DateTime<Local>> {
    let trimmed = value.trim();
    if let Ok(parsed) = DateTime::parse_from_rfc3339(trimmed) {
        return Some(parsed.with_timezone(&Local));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%dT%H:%M:%S") {
        return Some(naive.and_utc().with_timezone(&Local));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, "%Y-%m-%d %H:%M:%S") {
        return Some(naive.and_utc().with_timezone(&Local));
    }
    None
}

fn format_date_only(value: &str) -> String {
    let trimmed = value.trim();
    if let Ok(date) = NaiveDate::parse_from_str(&trimmed.chars().take(10).collect::<String>(), "%Y-%m-%d") {
        return date.format("%d %b %Y").to_string();
    }
    if let Some(local) = parse_local(trimmed) {
        return local.format("%d %b %Y").to_string();
    }
    trimmed.to_string()
}

fn title_case(value: &str) -> String {
    value
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn age_sex(age: Option<i64>, dob: Option<&str>, sex: &str) -> String {
    match age {
        Some(0) if dob.is_none() => sex.to_string(),
        Some(years) => format!("{years}Y / {sex}"),
        None => sex.to_string(),
    }
}

fn vital_parts(bundle: &VisitBundle) -> Vec<String> {
    let vitals = &bundle.vitals;
    let mut parts = Vec::new();
    if let (Some(sys), Some(dia)) = (vitals.bp_systolic, vitals.bp_diastolic) {
        parts.push(format!("BP: {sys}/{dia} mmHg"));
    }
    if let Some(spo2) = vitals.spo2_pct {
        parts.push(format!("SpO2: {spo2}%"));
    }
    if vitals.o2_support_lpm > 0.0 {
        parts.push(format!("O2: {} L/min", vitals.o2_support_lpm));
    }
    if let Some(rate) = vitals.resp_rate {
        parts.push(format!("RR: {rate} /min"));
    }
    if let Some(pulse) = vitals.pulse_bpm {
        parts.push(format!("HR: {pulse} /min"));
    }
    if let Some(temp) = vitals.temp_f {
        parts.push(format!("Temp: {temp}°F"));
    }
    if let Some(weight) = vitals.weight_kg {
        parts.push(format!("Wt: {weight} kg"));
    }
    parts
}
