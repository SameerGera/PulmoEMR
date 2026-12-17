# PulmoEMR — Local-First Desktop EMR Specification

## 1. Product Goal & Clinical Scope
A local-first, keyboard-driven Windows 10 desktop Electronic Medical Record (EMR) closely replicating HealthPlix's rapid OPD workflow, tailored specifically for a **solo practicing Pulmonologist & General Physician**.
- **Primary UX benchmark:** Complete a routine follow-up consultation (vitals, respiratory exam, copy/edit Rx, print) in under 30 seconds with minimal mouse usage.
- **Language policy:** English-first UI and default dosing strings. Arbitrary UTF-8 text (including Hindi/Devanagari) must be permitted in all clinical notes, advice, and custom instructions without artificial ASCII restrictions.
- **Deployment model:** Single-PC Windows 10 installation. Zero cloud dependencies. Zero required internet access.
- **Deferred (Post-MVP, Pre-Clinical Launch):** Automated encrypted backups and SQLCipher DB-level encryption. Architecture must keep the DB connection isolated so both can be added cleanly later.

## 2. Locked Technology Stack
- **Desktop Framework:** Tauri v2 (Rust backend in `src-tauri`, NSIS Windows installer configured with WebView2 `downloadBootstrapper` for Windows 10 compatibility).
- **Frontend:** React 19 + TypeScript (strict mode) + Vite + Tailwind CSS + Lucide icons.
- **Frontend State:** TanStack Query (IPC query/mutation caching) + Zustand (transient Visit Pad draft UI state).
- **Database:** SQLite via Rust `rusqlite` (`features = ["bundled"]`).
  - Location: `%LOCALAPPDATA%\PulmoEMR\clinic.db` (resolved via Tauri `app_local_data_dir()`).
  - Pragmas enforced on every startup: `PRAGMA journal_mode = WAL;`, `PRAGMA foreign_keys = ON;`, `PRAGMA synchronous = NORMAL;`, `PRAGMA busy_timeout = 5000;`.
- **Attachments Vault (Phase 5):** Local filesystem at `%LOCALAPPDATA%\PulmoEMR\attachments\{patient_id}\{visit_id}\` indexed by relative path and SHA-256 checksum in SQLite (no binary BLOBs inside SQLite).
- **Printing & PDF (Phase 4):** Deterministic A4/A5 PDF generation with millimeter margin calibration (`margin_top_mm`, `margin_bottom_mm`, `margin_left_mm`, `margin_right_mm`) for pre-printed clinic letterheads, plus a toggle for digital letterhead. Never rely on raw `window.print()` styling.

## 3. Core Architectural Invariants
1. **No Frontend SQL:** Do NOT use `tauri-plugin-sql`. All SQL queries, schema migrations, and transactions live strictly inside `src-tauri/src/db/`.
2. **Typed IPC Boundary:** Frontend communicates with Rust exclusively through strongly typed `#[tauri::command]` endpoints returning `Result<T, AppError>` serialized cleanly to TypeScript interfaces.
3. **Medico-Legal Immutability:** A visit starts as `draft`. Once `finalized`, its clinical fields, vitals, spirometry, and prescriptions are strictly immutable in the backend (Rust must reject mutations to finalized visits). Post-finalization corrections are append-only via `visit_addenda`.
4. **Prescription Snapshot Integrity:** `prescription_items` stores snapshot copies of `brand_name`, `generic_salt`, `formulation`, and `strength`. Editing or deleting a drug in `formulary_drugs` must never alter historical prescriptions.
5. **Indian OPD Demographic Reality:** Patients frequently report approximate age rather than exact DOB. Store both optional `dob` (ISO date) and `age_years` (integer) so fast registration never blocks on missing birth dates.

## 4. Relational Database Schema (v1)

```sql
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);

CREATE TABLE clinic_settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    doctor_name TEXT NOT NULL DEFAULT '',
    qualifications TEXT NOT NULL DEFAULT '',
    registration_no TEXT NOT NULL DEFAULT '',
    clinic_name TEXT NOT NULL DEFAULT '',
    clinic_address TEXT NOT NULL DEFAULT '',
    clinic_phone TEXT NOT NULL DEFAULT '',
    paper_size TEXT NOT NULL DEFAULT 'A4' CHECK (paper_size IN ('A4', 'A5')),
    use_digital_header INTEGER NOT NULL DEFAULT 1,
    margin_top_mm REAL NOT NULL DEFAULT 15.0,
    margin_bottom_mm REAL NOT NULL DEFAULT 15.0,
    margin_left_mm REAL NOT NULL DEFAULT 12.0,
    margin_right_mm REAL NOT NULL DEFAULT 12.0,
    updated_at TEXT NOT NULL
);

CREATE TABLE patients (
    id TEXT PRIMARY KEY,                    -- UUID v4
    uhid TEXT NOT NULL UNIQUE,              -- Human-readable ID e.g. EMR-00001
    full_name TEXT NOT NULL,
    phone TEXT,
    sex TEXT NOT NULL CHECK (sex IN ('M', 'F', 'O')),
    dob TEXT,                               -- Optional ISO YYYY-MM-DD
    age_years INTEGER,                      -- Used when DOB is unknown
    address TEXT,
    allergies_text TEXT DEFAULT '',
    chronic_conditions_text TEXT DEFAULT '',-- e.g. "Asthma, HTN, T2DM"
    smoking_status TEXT DEFAULT 'unknown' CHECK (smoking_status IN ('never', 'former', 'current', 'unknown')),
    smoking_pack_years REAL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_patients_name ON patients(full_name COLLATE NOCASE);
CREATE INDEX idx_patients_phone ON patients(phone);

CREATE TABLE formulary_drugs (
    id TEXT PRIMARY KEY,
    brand_name TEXT NOT NULL,
    generic_salt TEXT NOT NULL,
    formulation TEXT NOT NULL CHECK (formulation IN ('TAB', 'CAP', 'SYP', 'MDI', 'DPI', 'RESPULE', 'INJ', 'DROPS', 'OINT', 'OTHER')),
    strength TEXT NOT NULL DEFAULT '',
    default_dosage TEXT DEFAULT '',         -- e.g. "1-0-1" or "2 puffs BD"
    default_timing TEXT DEFAULT '',         -- e.g. "After food", "SOS"
    default_duration_days INTEGER,
    default_device_instruction TEXT DEFAULT '', -- e.g. "Use with spacer; rinse mouth"
    is_favorite INTEGER NOT NULL DEFAULT 0,
    usage_count INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_formulary_brand ON formulary_drugs(brand_name COLLATE NOCASE);
CREATE INDEX idx_formulary_salt ON formulary_drugs(generic_salt COLLATE NOCASE);

CREATE TABLE rx_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,              -- e.g. "Acute Asthma Exacerbation"
    category TEXT DEFAULT 'General',        -- "Pulmonology" | "General"
    description TEXT DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE rx_group_items (
    id TEXT PRIMARY KEY,
    rx_group_id TEXT NOT NULL REFERENCES rx_groups(id) ON DELETE CASCADE,
    formulary_id TEXT REFERENCES formulary_drugs(id) ON DELETE SET NULL,
    brand_name TEXT NOT NULL,
    generic_salt TEXT NOT NULL,
    formulation TEXT NOT NULL,
    strength TEXT NOT NULL DEFAULT '',
    is_tapered INTEGER NOT NULL DEFAULT 0,
    dosage_pattern TEXT DEFAULT '',
    timing TEXT DEFAULT '',
    device_instruction TEXT DEFAULT '',
    duration_days INTEGER,
    taper_steps_json TEXT,                  -- JSON array of {step_order, dose_text, duration_days}
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE clinical_templates (
    id TEXT PRIMARY KEY,
    template_type TEXT NOT NULL CHECK (template_type IN ('diagnosis', 'advice', 'lab_panel', 'chief_complaint')),
    title TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    usage_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE TABLE visits (
    id TEXT PRIMARY KEY,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    visit_date TEXT NOT NULL,               -- ISO-8601 datetime
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'finalized')),
    finalized_at TEXT,
    copied_from_visit_id TEXT REFERENCES visits(id),
    chief_complaints_json TEXT NOT NULL DEFAULT '[]', -- [{symptom, duration, notes}]
    general_exam_text TEXT DEFAULT '',
    respiratory_exam_json TEXT DEFAULT '{}',          -- Structured 6-zone lung findings + BAE
    diagnoses_json TEXT NOT NULL DEFAULT '[]',        -- [{label, icd10_code, is_primary}]
    lab_orders_json TEXT NOT NULL DEFAULT '[]',       -- [{test_name, notes}]
    advice_text TEXT DEFAULT '',
    follow_up_date TEXT,
    follow_up_notes TEXT DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX idx_visits_patient_date ON visits(patient_id, visit_date DESC);

CREATE TABLE visit_addenda (
    id TEXT PRIMARY KEY,
    visit_id TEXT NOT NULL REFERENCES visits(id),
    note TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE visit_vitals (
    visit_id TEXT PRIMARY KEY REFERENCES visits(id) ON DELETE CASCADE,
    bp_systolic INTEGER,
    bp_diastolic INTEGER,
    pulse_bpm INTEGER,
    temp_f REAL,
    weight_kg REAL,
    height_cm REAL,
    rbs_mgdl INTEGER,
    spo2_pct INTEGER,
    o2_support_lpm REAL DEFAULT 0,          -- 0 = Room Air; >0 = O2 flow in L/min
    resp_rate INTEGER,
    pefr_lpm INTEGER,
    mmrc_grade INTEGER CHECK (mmrc_grade IS NULL OR (mmrc_grade BETWEEN 0 AND 4)),
    act_or_cat_score INTEGER,
    score_type TEXT CHECK (score_type IS NULL OR score_type IN ('ACT', 'CAT'))
);

CREATE TABLE spirometry_records (
    id TEXT PRIMARY KEY,
    visit_id TEXT NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    pre_fev1_l REAL,
    pre_fev1_pct_pred REAL,
    pre_fvc_l REAL,
    pre_ratio_pct REAL,
    post_fev1_l REAL,
    post_fvc_l REAL,
    reversibility_pct REAL,
    interpretation TEXT DEFAULT ''
);

CREATE TABLE prescription_items (
    id TEXT PRIMARY KEY,
    visit_id TEXT NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    formulary_id TEXT REFERENCES formulary_drugs(id) ON DELETE SET NULL,
    brand_name TEXT NOT NULL,
    generic_salt TEXT NOT NULL,
    formulation TEXT NOT NULL,
    strength TEXT NOT NULL DEFAULT '',
    is_tapered INTEGER NOT NULL DEFAULT 0,
    dosage_pattern TEXT DEFAULT '',
    timing TEXT DEFAULT '',
    device_instruction TEXT DEFAULT '',
    duration_days INTEGER,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE prescription_taper_steps (
    id TEXT PRIMARY KEY,
    prescription_item_id TEXT NOT NULL REFERENCES prescription_items(id) ON DELETE CASCADE,
    step_order INTEGER NOT NULL,
    dose_text TEXT NOT NULL,
    duration_days INTEGER NOT NULL
);

CREATE TABLE visit_attachments (
    id TEXT PRIMARY KEY,
    visit_id TEXT NOT NULL REFERENCES visits(id) ON DELETE CASCADE,
    patient_id TEXT NOT NULL REFERENCES patients(id),
    category TEXT NOT NULL CHECK (category IN ('CXR', 'HRCT', 'PFT', 'LAB', 'OTHER')),
    original_filename TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    mime_type TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    created_at TEXT NOT NULL
);