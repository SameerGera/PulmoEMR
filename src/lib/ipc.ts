import { invoke } from "@tauri-apps/api/core";

function command<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  const host = window as Window & { __TAURI_INTERNALS__?: unknown };
  if (!host.__TAURI_INTERNALS__) {
    return Promise.reject({
      code: "io",
      message: "PulmoEMR backend is not running. Use the desktop window, not the browser tab.",
    });
  }
  return invoke<T>(name, args);
}

export type IpcErrorCode = "db" | "validation" | "notFound" | "visitFinalized" | "io";

export type IpcError = {
  code: IpcErrorCode;
  message: string;
};

export type PaperSize = "A4" | "A5";
export type Sex = "M" | "F" | "O";
export type SmokingStatus = "never" | "former" | "current" | "unknown";

export type ClinicSettings = {
  doctorName: string;
  qualifications: string;
  registrationNo: string;
  clinicName: string;
  clinicAddress: string;
  clinicPhone: string;
  paperSize: PaperSize;
  useDigitalHeader: boolean;
  marginTopMm: number;
  marginBottomMm: number;
  marginLeftMm: number;
  marginRightMm: number;
  updatedAt: string;
};

export type UpdateClinicSettings = {
  doctorName: string;
  qualifications: string;
  registrationNo: string;
  clinicName: string;
  clinicAddress: string;
  clinicPhone: string;
  paperSize: PaperSize;
  useDigitalHeader: boolean;
  marginTopMm: number;
  marginBottomMm: number;
  marginLeftMm: number;
  marginRightMm: number;
};

export type PatientSummary = {
  id: string;
  uhid: string;
  fullName: string;
  phone: string | null;
  sex: Sex;
  dob: string | null;
  ageYears: number | null;
  archivedAt: string | null;
  finalizedVisitCount: number;
};

export type Patient = {
  id: string;
  uhid: string;
  fullName: string;
  phone: string | null;
  sex: Sex;
  dob: string | null;
  ageYears: number | null;
  address: string | null;
  allergiesText: string;
  chronicConditionsText: string;
  smokingStatus: SmokingStatus;
  smokingPackYears: number | null;
  createdAt: string;
  updatedAt: string;
};

export type PatientInput = {
  fullName: string;
  phone: string | null;
  sex: Sex;
  dob: string | null;
  ageYears: number | null;
  address: string | null;
  allergiesText: string;
  chronicConditionsText: string;
  smokingStatus: SmokingStatus;
  smokingPackYears: number | null;
};

const IPC_CODES: readonly IpcErrorCode[] = ["db", "validation", "notFound", "visitFinalized", "io"];

function isIpcCode(value: unknown): value is IpcErrorCode {
  return typeof value === "string" && IPC_CODES.some((code) => code === value);
}

export function asIpcError(error: unknown): IpcError {
  if (typeof error === "string") {
    return { code: "io", message: error };
  }
  if (typeof error === "object" && error !== null) {
    const record = error as { code?: unknown; message?: unknown };
    if (typeof record.message === "string" && isIpcCode(record.code)) {
      return { code: record.code, message: record.message };
    }
    if (typeof record.message === "string") {
      return { code: "io", message: record.message };
    }
  }
  return { code: "io", message: "Request failed" };
}

export function getClinicSettings(): Promise<ClinicSettings> {
  return command<ClinicSettings>("get_clinic_settings");
}

export function updateClinicSettings(input: UpdateClinicSettings): Promise<ClinicSettings> {
  return command<ClinicSettings>("update_clinic_settings", { input });
}

export function searchPatients(query: string, limit: number, includeArchived = false): Promise<PatientSummary[]> {
  return command<PatientSummary[]>("search_patients", { query, limit, includeArchived });
}

export function archivePatient(patientId: string, archived: boolean): Promise<void> {
  return command<void>("archive_patient", { patientId, archived });
}

export function deletePatient(patientId: string): Promise<void> {
  return command<void>("delete_patient", { patientId });
}

export function getPatient(id: string): Promise<Patient> {
  return command<Patient>("get_patient", { id });
}

export function createPatient(input: PatientInput): Promise<Patient> {
  return command<Patient>("create_patient", { input });
}

export function updatePatient(id: string, input: PatientInput): Promise<Patient> {
  return command<Patient>("update_patient", { id, input });
}

export type Formulation = "TAB" | "CAP" | "SYP" | "MDI" | "DPI" | "RESPULE" | "INJ" | "DROPS" | "OINT" | "OTHER";
export type TemplateType = "diagnosis" | "advice" | "lab_panel" | "chief_complaint";

export type FormularyDrug = {
  id: string;
  brandName: string;
  genericSalt: string;
  formulation: Formulation;
  strength: string;
  defaultDosage: string;
  defaultTiming: string;
  defaultDurationDays: number | null;
  defaultDeviceInstruction: string;
  isFavorite: boolean;
  usageCount: number;
  isActive: boolean;
  createdAt: string;
};

export type FormularyInput = {
  brandName: string;
  genericSalt: string;
  formulation: Formulation;
  strength: string;
  defaultDosage: string;
  defaultTiming: string;
  defaultDurationDays: number | null;
  defaultDeviceInstruction: string;
  isFavorite: boolean;
};

export type TaperStep = {
  stepOrder: number;
  doseText: string;
  durationDays: number;
};

export type RxGroupSummary = {
  id: string;
  name: string;
  category: string;
  description: string;
};

export type RxGroupItem = {
  id: string;
  formularyId: string | null;
  brandName: string;
  genericSalt: string;
  formulation: Formulation;
  strength: string;
  isTapered: boolean;
  dosagePattern: string;
  timing: string;
  deviceInstruction: string;
  durationDays: number | null;
  taperSteps: TaperStep[];
  sortOrder: number;
};

export type RxGroup = RxGroupSummary & { items: RxGroupItem[] };

export type RxGroupItemInput = {
  formularyId: string | null;
  brandName: string;
  genericSalt: string;
  formulation: Formulation;
  strength: string;
  isTapered: boolean;
  dosagePattern: string;
  timing: string;
  deviceInstruction: string;
  durationDays: number | null;
  taperSteps: TaperStep[];
};

export type SaveRxGroup = {
  id: string | null;
  name: string;
  category: string;
  description: string;
  items: RxGroupItemInput[];
};

export type ClinicalTemplate = {
  id: string;
  templateType: TemplateType;
  title: string;
  payload: { text?: string; tests?: string[] };
  usageCount: number;
  createdAt: string;
};

export type SaveTemplate = {
  id: string | null;
  templateType: TemplateType;
  title: string;
  payload: { text?: string; tests?: string[] };
};

export const FORMULATIONS: readonly Formulation[] = ["TAB", "CAP", "SYP", "MDI", "DPI", "RESPULE", "INJ", "DROPS", "OINT", "OTHER"];

export function listFormulary(query: string, favoritesOnly: boolean, includeInactive: boolean, limit: number): Promise<FormularyDrug[]> {
  return command<FormularyDrug[]>("list_formulary", { query, favoritesOnly, includeInactive, limit });
}

export function createFormularyDrug(input: FormularyInput): Promise<FormularyDrug> {
  return command<FormularyDrug>("create_formulary_drug", { input });
}

export function updateFormularyDrug(id: string, input: FormularyInput): Promise<FormularyDrug> {
  return command<FormularyDrug>("update_formulary_drug", { id, input });
}

export function setFormularyActive(id: string, isActive: boolean): Promise<FormularyDrug> {
  return command<FormularyDrug>("set_formulary_active", { id, isActive });
}

export function toggleFormularyFavorite(id: string): Promise<FormularyDrug> {
  return command<FormularyDrug>("toggle_formulary_favorite", { id });
}

export function listRxGroups(query: string): Promise<RxGroupSummary[]> {
  return command<RxGroupSummary[]>("list_rx_groups", { query });
}

export function getRxGroup(id: string): Promise<RxGroup> {
  return command<RxGroup>("get_rx_group", { id });
}

export function saveRxGroup(input: SaveRxGroup): Promise<RxGroup> {
  return command<RxGroup>("save_rx_group", { input });
}

export function deleteRxGroup(id: string): Promise<void> {
  return command<void>("delete_rx_group", { id });
}

export function listTemplates(templateType: TemplateType | null): Promise<ClinicalTemplate[]> {
  return command<ClinicalTemplate[]>("list_templates", { templateType });
}

export function saveTemplate(input: SaveTemplate): Promise<ClinicalTemplate> {
  return command<ClinicalTemplate>("save_template", { input });
}

export function deleteTemplate(id: string): Promise<void> {
  return command<void>("delete_template", { id });
}

export type Complaint = { symptom: string; duration: string; notes: string };
export type Diagnosis = { label: string; icd10Code: string | null; isPrimary: boolean };
export type LabOrder = { testName: string; notes: string };
export type ZoneKey = "RUL" | "RML" | "RLL" | "LUL" | "Lingular" | "LLL";
export type ZoneFinding = { breathSounds: string; added: string; note: string };
export type RespiratoryExam = { airEntry: string } & Record<ZoneKey, ZoneFinding>;

export type Vitals = {
  bpSystolic: number | null;
  bpDiastolic: number | null;
  pulseBpm: number | null;
  tempF: number | null;
  weightKg: number | null;
  heightCm: number | null;
  rbsMgdl: number | null;
  spo2Pct: number | null;
  o2SupportLpm: number;
  respRate: number | null;
  pefrLpm: number | null;
  mmrcGrade: number | null;
  actOrCatScore: number | null;
  scoreType: string | null;
};

export type Spirometry = {
  id: string;
  preFev1L: number | null;
  preFev1PctPred: number | null;
  preFvcL: number | null;
  preRatioPct: number | null;
  postFev1L: number | null;
  postFvcL: number | null;
  reversibilityPct: number | null;
  interpretation: string;
};

export type PrescriptionItem = {
  id: string;
  formularyId: string | null;
  brandName: string;
  genericSalt: string;
  formulation: Formulation;
  strength: string;
  isTapered: boolean;
  dosagePattern: string;
  timing: string;
  deviceInstruction: string;
  durationDays: number | null;
  sortOrder: number;
  taperSteps: TaperStep[];
};

export type Visit = {
  id: string;
  patientId: string;
  visitDate: string;
  status: string;
  finalizedAt: string | null;
  copiedFromVisitId: string | null;
  chiefComplaints: Complaint[];
  generalExamText: string;
  respiratoryExam: RespiratoryExam;
  diagnoses: Diagnosis[];
  labOrders: LabOrder[];
  adviceText: string;
  followUpDate: string | null;
  followUpNotes: string;
  createdAt: string;
  updatedAt: string;
};

export type VisitPatient = {
  id: string;
  uhid: string;
  fullName: string;
  sex: string;
  dob: string | null;
  ageYears: number | null;
  allergiesText: string;
  chronicConditionsText: string;
};

export type VisitBundle = {
  visit: Visit;
  vitals: Vitals;
  spirometry: Spirometry | null;
  items: PrescriptionItem[];
  patient: VisitPatient;
};

export type VisitTimelineItem = {
  id: string;
  visitDate: string;
  status: string;
  primaryDiagnosis: string;
  itemCount: number;
};

export type SaveVisitDraft = {
  id: string;
  chiefComplaints: Complaint[];
  generalExamText: string;
  respiratoryExam: RespiratoryExam;
  diagnoses: Diagnosis[];
  labOrders: LabOrder[];
  adviceText: string;
  followUpDate: string | null;
  followUpNotes: string;
  vitals: Vitals;
  spirometry: Spirometry | null;
  items: PrescriptionItem[];
};

export function createVisit(patientId: string): Promise<Visit> {
  return command<Visit>("create_visit", { patientId });
}

export function getVisit(id: string): Promise<VisitBundle> {
  return command<VisitBundle>("get_visit", { id });
}

export function listVisits(patientId: string): Promise<VisitTimelineItem[]> {
  return command<VisitTimelineItem[]>("list_visits", { patientId });
}

export function saveVisitDraft(draft: SaveVisitDraft): Promise<VisitBundle> {
  return command<VisitBundle>("save_visit_draft", { draft });
}

export function copyLastRx(visitId: string, replace: boolean): Promise<VisitBundle> {
  return command<VisitBundle>("copy_last_rx", { visitId, replace });
}

export function applyRxGroup(visitId: string, rxGroupId: string): Promise<VisitBundle> {
  return command<VisitBundle>("apply_rx_group", { visitId, rxGroupId });
}

export function applyTemplate(visitId: string, templateId: string): Promise<VisitBundle> {
  return command<VisitBundle>("apply_template", { visitId, templateId });
}

export type VisitAddendum = { id: string; note: string; createdAt: string };

export function finalizeVisit(visitId: string): Promise<VisitBundle> {
  return command<VisitBundle>("finalize_visit", { visitId });
}

export function addVisitAddendum(visitId: string, note: string): Promise<VisitAddendum> {
  return command<VisitAddendum>("add_visit_addendum", { visitId, note });
}

export function listVisitAddenda(visitId: string): Promise<VisitAddendum[]> {
  return command<VisitAddendum[]>("list_visit_addenda", { visitId });
}

export function deleteDraftVisit(visitId: string): Promise<void> {
  return command<void>("delete_draft_visit", { visitId });
}

export function renderVisitPdf(visitId: string): Promise<{ pdfBase64: string }> {
  return command<{ pdfBase64: string }>("render_visit_pdf", { visitId });
}

export function printVisitPdf(visitId: string): Promise<{ path: string }> {
  return command<{ path: string }>("print_visit_pdf", { visitId });
}

export type TrendPoint = { visitId: string; visitDate: string; value: number };

export type PatientTrends = {
  fev1Pre: TrendPoint[];
  fev1Pct: TrendPoint[];
  fev1Post: TrendPoint[];
  pefr: TrendPoint[];
  spo2: TrendPoint[];
  o2SupportLpm: TrendPoint[];
  systolic: TrendPoint[];
  diastolic: TrendPoint[];
  weight: TrendPoint[];
};

export type AttachmentCategory = "CXR" | "HRCT" | "PFT" | "LAB" | "OTHER";

export type Attachment = {
  id: string;
  visitId: string;
  patientId: string;
  category: AttachmentCategory;
  originalFilename: string;
  relativePath: string;
  absolutePath: string;
  mimeType: string;
  sha256: string;
  createdAt: string;
};

export function getPatientTrends(patientId: string): Promise<PatientTrends> {
  return command<PatientTrends>("get_patient_trends", { patientId });
}

export function importAttachment(visitId: string, category: AttachmentCategory, sourcePath: string): Promise<Attachment> {
  return command<Attachment>("import_attachment", { visitId, category, sourcePath });
}

export function listAttachments(patientId: string): Promise<Attachment[]> {
  return command<Attachment[]>("list_attachments", { patientId });
}

export function listAttachmentsForVisit(visitId: string): Promise<Attachment[]> {
  return command<Attachment[]>("list_attachments_for_visit", { visitId });
}

export function deleteAttachment(id: string): Promise<void> {
  return command<void>("delete_attachment", { id });
}

export function readAttachmentBytes(id: string): Promise<{ mimeType: string; dataBase64: string }> {
  return command<{ mimeType: string; dataBase64: string }>("read_attachment_bytes", { id });
}

export type CloudBackupStatus = {
  hasOAuthConfig: boolean;
  connectedEmail: string | null;
  hasSavedPassphrase: boolean;
  autoBackupEnabled: boolean;
  syncAttachmentsEnabled: boolean;
  syncedAttachmentCount: number;
  pendingAttachmentCount: number;
  lastBackupAt: string | null;
  lastBackupFilename: string | null;
  lastBackupSizeBytes: number | null;
  lastError: string | null;
};

export type CloudBackupFile = {
  id: string;
  name: string;
  createdTime: string | null;
  sizeBytes: number | null;
};

export type RestoreSummary = {
  restoredAttachments: number;
  missingOnDrive: number;
  failedDecryptAttachments: number;
};

export function getCloudBackupStatus(): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("get_cloud_backup_status");
}

export function connectGoogleDrive(): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("connect_google_drive");
}

export function disconnectGoogleDrive(): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("disconnect_google_drive");
}

export function setBackupPassphrase(passphrase: string, remember: boolean): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("set_backup_passphrase", { passphrase, remember });
}

export function clearBackupPassphrase(): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("clear_backup_passphrase");
}

export type CloudBackupProgress = {
  stage: string;
  percent: number;
  detail: string | null;
};

export function setAutoBackupEnabled(enabled: boolean): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("set_auto_backup_enabled", { enabled });
}

export function setSyncAttachmentsEnabled(enabled: boolean): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("set_sync_attachments_enabled", { enabled });
}

export function runCloudBackup(passphraseOverride: string | null): Promise<CloudBackupStatus> {
  return command<CloudBackupStatus>("run_cloud_backup", { passphraseOverride });
}

export function listCloudBackups(): Promise<CloudBackupFile[]> {
  return command<CloudBackupFile[]>("list_cloud_backups");
}

export function restoreCloudBackup(fileId: string, passphrase: string, restoreAttachments: boolean): Promise<RestoreSummary> {
  return command<RestoreSummary>("restore_cloud_backup", { fileId, passphrase, restoreAttachments });
}

export function ageLabel(ageYears: number | null, dob: string | null): string {
  if (ageYears !== null) {
    return String(ageYears);
  }
  if (dob) {
    return dob;
  }
  return "—";
}
