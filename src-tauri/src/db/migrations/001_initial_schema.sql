CREATE TABLE IF NOT EXISTS schema_migrations (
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
    id TEXT PRIMARY KEY,
    uhid TEXT NOT NULL UNIQUE,
    full_name TEXT NOT NULL,
    phone TEXT,
    sex TEXT NOT NULL CHECK (sex IN ('M', 'F', 'O')),
    dob TEXT,
    age_years INTEGER,
    address TEXT,
    allergies_text TEXT DEFAULT '',
    chronic_conditions_text TEXT DEFAULT '',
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
    default_dosage TEXT DEFAULT '',
    default_timing TEXT DEFAULT '',
    default_duration_days INTEGER,
    default_device_instruction TEXT DEFAULT '',
    is_favorite INTEGER NOT NULL DEFAULT 0,
    usage_count INTEGER NOT NULL DEFAULT 0,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL
);

CREATE INDEX idx_formulary_brand ON formulary_drugs(brand_name COLLATE NOCASE);
CREATE INDEX idx_formulary_salt ON formulary_drugs(generic_salt COLLATE NOCASE);

CREATE TABLE rx_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    category TEXT DEFAULT 'General',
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
    taper_steps_json TEXT, -- [{stepOrder, doseText, durationDays}]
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
    visit_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'finalized')),
    finalized_at TEXT,
    copied_from_visit_id TEXT REFERENCES visits(id) ON DELETE SET NULL,
    chief_complaints_json TEXT NOT NULL DEFAULT '[]', -- [{symptom, duration, notes}]
    general_exam_text TEXT DEFAULT '',
    respiratory_exam_json TEXT DEFAULT '{}', -- airEntry: equal|reducedRight|reducedLeft|absent; zones RUL RML RLL LUL Lingular LLL: breathSounds, added, note
    diagnoses_json TEXT NOT NULL DEFAULT '[]', -- [{label, icd10Code, isPrimary}]
    lab_orders_json TEXT NOT NULL DEFAULT '[]', -- [{testName, notes}]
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
    o2_support_lpm REAL DEFAULT 0,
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

INSERT INTO clinic_settings (id, updated_at)
VALUES (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'));
