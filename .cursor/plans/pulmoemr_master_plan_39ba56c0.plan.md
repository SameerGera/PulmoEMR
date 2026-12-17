---
name: "PulmoEMR Master Plan"
overview: "One architecture for all five PulmoEMR phases: a single SQLite v1 schema and IPC/keyboard/path contracts defined up front, then built one phase at a time. Phase 1 is specified file-by-file; Phases 2–5 stay blueprints so Build Mode does not scaffold them early."
todos:
  - id: "phase-1-foundation"
    content: "Phase 1: Tauri v2 shell, full v1 migration, clinic path, settings, patient registry, shortcut constants"
    status: pending
  - id: "phase-2-speed"
    content: "Phase 2: Formulary, Rx groups, templates, starter seed, autocomplete"
    status: pending
  - id: "phase-3-visit"
    content: "Phase 3: Visit pad, vitals, 6-zone exam, spirometry, Rx builder, copy-last-Rx, autosave"
    status: pending
  - id: "phase-4-print"
    content: "Phase 4: Finalize lock, addenda, krilla A4/A5 PDF, preview and OS print"
    status: pending
  - id: "phase-5-vault"
    content: "Phase 5: Finalized-visit trends (uPlot) and SHA-256 attachment vault with side-by-side viewer"
    status: pending
isProject: false
---

# PulmoEMR Master Plan

HealthPlix benchmark for this app: one dense OPD screen, brand-or-salt drug entry, Indian dose strings (`1-0-1`, `BD`, `SOS`) as free text, copy of the previous prescription including steroid tapers, and a real PDF (not HTML print) the moment a visit is finalized. English UI. Hindi and any other UTF-8 text allowed in names, notes, advice, and custom dose lines. No login (solo PC). No `tauri-plugin-sql`.

Build Mode runs **one phase per session**. Each phase below is the only work order for that session. Do not create later-phase files early. Exception: Phase 1 applies the **entire v1 DDL** (empty tables are fine). Later phases add commands and UI, not a second schema, unless a gap in this plan is wrong.

Every implementation session ends with at most one `cargo check` in `src-tauri/` and one `npx tsc --noEmit`. No test files, no `cargo test`, no `npm run dev` / `tauri dev`, no browser. Hand off a file list plus the Manual Test Checklist from that phase.

## Shared architecture (define once)

```mermaid
flowchart LR
  shell[ReactShell] -->|invoke from api/core| cmds[SyncTauriCommands]
  cmds --> db[DbMutex]
  db --> sqlite["clinic.db WAL"]
  cmds --> pdf[krillaPdfPhase4]
  cmds --> files[AttachmentCopyPhase5]
```

### Target tree

Phase tags show **when the file is created**. Phase 1 must not add P2–P5 files.

```
src-tauri/
  Cargo.toml                          P1
  tauri.conf.json                     P1
  capabilities/default.json           P1; P4 adds opener; P5 adds dialog
  fonts/NotoSans-Regular.ttf          P4
  fonts/NotoSans-Bold.ttf             P4
  fonts/NotoSansDevanagari-Regular.ttf P4
  src/main.rs                         P1
  src/lib.rs                          P1; handler list grows each phase
  src/error.rs                        P1
  src/state.rs                        P1  Db(Mutex<Connection>)
  src/paths.rs                        P1  clinic root only
  src/commands/mod.rs                 P1
  src/commands/settings.rs            P1
  src/commands/patients.rs            P1
  src/commands/formulary.rs           P2
  src/commands/rx_groups.rs           P2
  src/commands/templates.rs           P2
  src/commands/visits.rs              P3; P4 adds finalize + addenda
  src/commands/pdf.rs                 P4
  src/commands/trends.rs              P5
  src/commands/attachments.rs         P5
  src/db/mod.rs                       P1
  src/db/migrate.rs                   P1
  src/db/migrations/001_initial_schema.sql  P1 full v1 DDL
  src/db/seed.rs                      P2
  src/db/seeds/starter.json           P2
  src/pdf/mod.rs                      P4
  src/pdf/layout.rs                   P4
src/
  main.tsx App.tsx index.css          P1
  lib/ipc.ts                          P1; append types each phase
  lib/queryClient.ts                  P1
  lib/shortcuts.ts                    P1 full chord map
  stores/shell.ts                     P1
  stores/visitDraft.ts                P3
  components/shell/AppShell.tsx       P1
  components/shell/CommandPalette.tsx P1
  components/ui/Autocomplete.tsx      P2
  features/patients/*                 P1
  features/settings/SettingsScreen.tsx P1
  features/formulary/*                P2
  features/rx-groups/*                P2
  features/templates/*                P2
  features/visit/*                    P3
  features/print/PrintPreview.tsx     P4
  features/trends/TrendPanel.tsx      P5
  features/vault/DocumentVault.tsx    P5
```

No React Router. `shell.ts` holds `view`: `registry | patient | settings`, plus later `formulary | rxGroups | templates | visit | trends | vault`. Overlays are a stack: palette, modal, autocomplete.

### Invariants

- **Tauri:** `tauri = "2"` with `features = ["protocol-asset"]`, `@tauri-apps/api` v2, frontend calls `invoke` from `@tauri-apps/api/core` only. Commands are synchronous except `render_visit_pdf` (Phase 4) and `import_attachment` (Phase 5): those are `async`, take the DB mutex only long enough to read or insert, then do krilla / file copy+hash inside `spawn_blocking`. `State<Db>` with `std::sync::Mutex<Connection>` (`Connection` is `Send`, not `Sync`). Map a poisoned lock to `AppError`. No `.unwrap()` / `.expect()` in command handlers.
- **Clinic path (spec vs Tauri):** `app_local_data_dir()` is `%LOCALAPPDATA%\<identifier>` and on Windows it is also the WebView2 profile. Do **not** put `clinic.db` there. Identifier stays `com.pulmoemr.desktop`. One helper in [`src-tauri/src/paths.rs`](src-tauri/src/paths.rs): `local_data_dir().join("PulmoEMR")` → `%LOCALAPPDATA%\PulmoEMR\clinic.db` and `%LOCALAPPDATA%\PulmoEMR\attachments\{patient_id}\{visit_id}\`. Create the root at startup. WebView2 stays in the default identifier folder.
- **SQLite:** `rusqlite` feature `bundled` only. Open happens in one function `open_clinic_db(path)` so a later `bundled-sqlcipher` build plus `PRAGMA key` is a single swap. Every open runs `journal_mode=WAL`, `foreign_keys=ON`, `synchronous=NORMAL`, `busy_timeout=5000`. Writes use `transaction_with_behavior(Immediate)`. No second connection in MVP. Future backup is a **later** `VACUUM INTO` / `Connection::backup` on a second connection; do not add `backup.rs` now. Leave a one-line comment on `open_clinic_db` naming that hook.
- **Errors:** one `AppError` (`thiserror`) with IPC JSON `{ code, message }` where `code` is `db | validation | notFound | visitFinalized | io`. TS type of the same name lives in `ipc.ts`.
- **Serde:** `#[serde(rename_all = "camelCase")]` on every command struct. Mirror 1:1 in [`src/lib/ipc.ts`](src/lib/ipc.ts). No `any`. JSON columns are parsed into Rust structs and rewritten as canonical JSON (frontend must not persist ad-hoc shapes).
- **UTF-8:** no ASCII regex on names, notes, advice, dose text, or instructions. LIKE search escapes `%` and `_`. Length limits use Unicode scalar counts.
- **UI:** slate / white / teal, dense, Lucide icons, zero marketing copy. TanStack Query for server state. Zustand only for shell view, overlay stack, and (Phase 3) the visit draft.
- **Assets (configured in Phase 1, used in Phase 5):** `assetProtocol.enable: true`, scope allow `$LOCALDATA/PulmoEMR/**` only. CSP: `default-src 'self'; img-src 'self' asset: http://asset.localhost blob: data:; worker-src 'self' blob:; connect-src 'self' ipc: http://ipc.localhost; style-src 'self' 'unsafe-inline'`. `worker-src` is required so Phase 4/5 `pdfjs-dist` workers are not blocked. Images use `convertFileSrc`. Prescription preview and vault PDFs use IPC bytes (do not add `asset:` to `connect-src`). Dialog plugin is Phase 5 only. Opener plugin is Phase 4 only.

### Canonical JSON (SQL comments in `001_initial_schema.sql`, enforced in Rust when that phase writes them)

- Complaints: `[{ symptom, duration, notes }]`
- Diagnoses: `[{ label, icd10Code, isPrimary }]` — no ICD catalog in MVP; code is optional free text
- Labs: `[{ testName, notes }]`
- Respiratory exam, six zones `RUL RML RLL LUL Lingular LLL` plus `airEntry` (`equal | reducedRight | reducedLeft | absent`). Each zone: `breathSounds` (`vesicular | bronchial | diminished | absent`), `added` (`none | wheeze | crackles | rhonchi | pleuralRub`), `note`
- Taper steps: `[{ stepOrder, doseText, durationDays }]` sorted by `stepOrder`. `isTapered = 1` iff the list is non-empty

### Shortcut map (implement handlers only for the active phase; constants all live in `shortcuts.ts` from Phase 1)

Global, `preventDefault` when handled:

- `Ctrl+K` — command palette; query is patient search (name, phone, UHID). Enter opens the highlighted patient
- `Ctrl+N` — new patient (always, including on the visit screen)
- `Ctrl+,` — settings
- `Esc` — close autocomplete, else modal, else palette. Never exits the app
- `Tab` / `Shift+Tab` — field order. Modals trap focus

Visit screen only (Phase 3+), ignored while a modal or palette is open:

- `Alt+1` complaints, `Alt+2` vitals, `Alt+3` lung grid, `Alt+4` spirometry, `Alt+5` drug search (Rx quick-entry), `Alt+6` advice and follow-up
- `Ctrl+Shift+N` — new draft visit for the open patient
- `Ctrl+Shift+L` — Copy Last Rx
- `Ctrl+S` — flush draft
- `Enter` in a single-line field moves to the next field. `Enter` in a textarea inserts a newline
- Dose field only: `Ctrl+1` `1-0-0`, `Ctrl+2` `0-0-1`, `Ctrl+3` `1-0-1`, `Ctrl+4` `1-1-1`, `Ctrl+5` `BD`, `Ctrl+6` `TDS`, `Ctrl+7` `SOS`, `Ctrl+8` `HS` (insert text, do not change view)

Phase 4, visit screen, no modal:

- `Ctrl+Enter` — finalize (works even inside a textarea)
- `Ctrl+P` — PDF preview

Autocomplete (Phase 2 component, used by Rx in Phase 3): `Up`/`Down` move, `Enter` selects, `Tab` selects and moves forward, `Esc` closes and keeps the typed text.

Phase 1 nav shows Registry and Settings only. Palette actions gain Formulary, Rx Groups, and Templates in Phase 2, and Trends / Documents in Phase 5. No `Ctrl+1..4` view switching (those chords belong to the dose field).

### PDF engine (Phase 4 — locked)

**Use `krilla` with default features (`simple-text` → `rustybuzz`).** Do not pin the crates.io version in Phase 1. At the start of Phase 4, confirm the current exact version and feature flags on crates.io, then pin that version before any layout code. Pure Rust, no WebView print, no extra binary, works inside a Windows 10 Tauri v2 NSIS build. `rustybuzz` shapes Devanagari (conjuncts, matras, reordering). krilla writes `/ActualText` so copy-paste of Hindi works in Chrome and Acrobat. Embed OFL **Noto Sans Regular, Noto Sans Bold, and Noto Sans Devanagari** with `include_bytes!` (no runtime download). Bold is for the digital header and patient line. Page size is explicit points: A4 `595.28 × 841.89`, A5 `419.53 × 595.28`. Millimeters convert as `mm * 72 / 25.4`.

Trade-offs: krilla is younger than `printpdf`; keep all drawing behind `pdf::render_visit(...) -> Vec<u8>` so the rest of the app never calls krilla directly. `printpdf` alone is rejected because it does not shape Devanagari. `window.print()` and HTML-to-PDF are rejected by the spec. If krilla does not fall back per script automatically, `layout.rs` splits runs on the Devanagari block and draws them with the Devanagari font. Ship static TTF/OTF, not variable fonts.

---

## Phase 1 — Foundation, schema, settings, registry

### Deliverables

Scaffold with the Tauri 2 + React-TS + Vite template, then reshape to the P1 tree above. Pin React 19, TypeScript `strict: true`, Tailwind v4 (`@tailwindcss/vite`), TanStack Query, Zustand, Lucide, `@tauri-apps/api` / CLI v2.

Rust deps this phase only: `tauri` 2 with `features = ["protocol-asset"]`, `serde`, `serde_json`, `rusqlite` (`bundled`), `thiserror`, `uuid` (v4), `chrono`.

[`tauri.conf.json`](src-tauri/tauri.conf.json): `productName` `PulmoEMR`, `identifier` `com.pulmoemr.desktop`, NSIS target, `bundle.windows.webviewInstallMode.type = "downloadBootstrapper"` (`silent: true`), `bundle.windows.nsis.installMode = "currentUser"`. Asset protocol and CSP as in Shared architecture. Do not run the installer build.

**Migration runner** ([`db/migrate.rs`](src-tauri/src/db/migrate.rs)): embedded `include_str!` of `001_initial_schema.sql`. On startup, inside one `IMMEDIATE` transaction, **before** any version query:

```sql
CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at TEXT NOT NULL
);
```

Then, if version `1` is absent, `execute_batch` the file and `INSERT` version `1` with an ISO timestamp. The same `CREATE TABLE schema_migrations` inside `001_initial_schema.sql` must be `CREATE TABLE IF NOT EXISTS` so the pre-create and the batch do not collide. Runner is an explicit list `[(1, include_str!(...))]`, not a directory scan. The SQL file is the spec DDL (all tables and indexes from `schema_migrations` through `visit_attachments`) with one FK change: `visits.copied_from_visit_id` is `TEXT REFERENCES visits(id) ON DELETE SET NULL`. Plus:

```sql
INSERT INTO clinic_settings (id, updated_at)
VALUES (1, strftime('%Y-%m-%dT%H:%M:%SZ','now'));
```

**IPC** (register only these):

- `get_clinic_settings() -> ClinicSettings`
- `update_clinic_settings(input) -> ClinicSettings` — `paperSize` in `A4|A5`; each margin finite and `>= 0`; `useDigitalHeader` boolean; text fields may be empty and may be Hindi; single row `id = 1`. Cross-field check against the selected page: A4 is `210 × 297` mm, A5 is `148 × 210` mm. Reject unless printable width `(pageWidth - marginLeft - marginRight) >= 40` and printable height `(pageHeight - marginTop - marginBottom) >= 50`
- `search_patients(query, limit) -> PatientSummary[]` — blank query returns the 50 most recently updated; otherwise name `COLLATE NOCASE`, phone, or UHID. `limit` clamped to 1..=100
- `get_patient(id) -> Patient`
- `create_patient(input) -> Patient`
- `update_patient(id, input) -> Patient`

`create_patient` inside one `IMMEDIATE` transaction:

```sql
SELECT MAX(CAST(substr(uhid, 5) AS INTEGER))
FROM patients
WHERE uhid GLOB 'EMR-[0-9]*'
  AND substr(uhid, 5) NOT GLOB '*[^0-9]*';
```

`next = max.unwrap_or(0) + 1`, `uhid = format!("EMR-{next:05}")` (width grows past 99999). Never `COUNT(*)`. UUID v4 for `id`. Timestamps `chrono` UTC RFC3339 with seconds.

Validation: `fullName` trim non-empty, max 200 scalars; `sex` in `M|F|O`; `dob` optional `YYYY-MM-DD`; `ageYears` optional 0..=130; **neither DOB nor age is required**; `phone` optional, duplicates allowed, no digit regex; `smokingStatus` enum default `unknown`; `smokingPackYears` null or `>= 0`; allergies and chronic conditions default `''`. No patient delete.

**UI:** shell top bar (clinic name from settings, search affordance, New patient, Settings). Registry table: UHID, name, age or DOB, sex, phone. Enter opens the chart. `Ctrl+N` opens the registration form. Chart is demographics plus Edit only (no visit button). Settings form: doctor, qualifications, registration number, clinic name, address, phone, paper size, digital header, four margins. Save button and `Ctrl+S` on that screen. `Esc` closes form or palette.

### Manual Test Checklist

1. `npm run tauri dev`. Confirm `%LOCALAPPDATA%\PulmoEMR\clinic.db` exists and the WebView profile is under the identifier folder, not beside the db.
2. Settings: save a Hindi clinic name and a legal A5 margin set; restart and confirm they persist. A set whose leftover width is under 40mm or height under 50mm is rejected.
3. `Ctrl+N`, register a patient with age and no DOB, then one with DOB and no age, then one with a Devanagari name. UHIDs are `EMR-00001`, `EMR-00002`, `EMR-00003`.
4. `Ctrl+K` finds by name fragment, phone, and UHID. Enter opens the chart. `Esc` closes the palette. Edit the patient and confirm the UHID does not change.
5. Kill and reopen during a second create; the next UHID still increments by 1 (no duplicate, no gap from `COUNT(*)`).

---

## Phase 2 — Formulary, Rx groups, templates

### Deliverables

Commands (all reject bad enums; soft-deactivate drugs, never hard-delete if you can avoid it — `set_formulary_active` flips `is_active`):

- `list_formulary`, `get_formulary_drug`, `create_formulary_drug`, `update_formulary_drug`, `set_formulary_active`, `toggle_formulary_favorite`
- `list_rx_groups`, `get_rx_group` (items + parsed taper), `save_rx_group` (replace items in one transaction), `delete_rx_group`
- `list_templates`, `save_template`, `delete_template`

Startup: if `formulary_drugs` is empty, seed from [`starter.json`](src-tauri/src/db/seeds/starter.json) inside one transaction. Re-running never duplicates.

Seed shape:

```json
{
  "drugs": [{
    "brandName": "Foracort 200",
    "genericSalt": "Formoterol + Budesonide",
    "formulation": "MDI",
    "strength": "6/200 mcg",
    "defaultDosage": "2 puffs BD",
    "defaultTiming": "",
    "defaultDurationDays": null,
    "defaultDeviceInstruction": "Rinse mouth after use",
    "isFavorite": true
  }],
  "groups": [{
    "name": "Acute Asthma Exacerbation",
    "category": "Pulmonology",
    "items": [{
      "brandName": "Wysolone",
      "genericSalt": "Prednisolone",
      "formulation": "TAB",
      "strength": "10 mg",
      "isTapered": true,
      "dosagePattern": "",
      "timing": "After food",
      "deviceInstruction": "",
      "durationDays": null,
      "taperSteps": [
        { "stepOrder": 1, "doseText": "40 mg OD", "durationDays": 5 },
        { "stepOrder": 2, "doseText": "20 mg OD", "durationDays": 5 },
        { "stepOrder": 3, "doseText": "10 mg OD", "durationDays": 5 }
      ]
    }]
  }],
  "templates": [{
    "templateType": "advice",
    "title": "Inhaler technique",
    "payload": { "text": "Use with spacer. Rinse mouth after ICS." }
  }]
}
```

About **90 drugs**: SABA/SAMA, LABA/LAMA, ICS and ICS/LABA MDI+DPI, triple therapy, neb respules, oral steroids, respiratory and GP antibiotics, mucolytics / montelukast / antihistamines, cough / PPI / antipyretic, common HTN / DM / statin. Four groups: acute asthma (with the taper above), COPD exacerbation, URTI symptomatic, stable asthma. Templates: cough, dyspnea, wheeze complaints; spacer and smoking-cessation advice; one lab panel (CBC, CXR PA, spirometry). Group seed resolves `formularyId` by `(brandName, formulation, strength)` after drugs insert. Snapshot columns are still copied onto `rx_group_items`.

`Autocomplete`: generic, keyboard as in the shortcut map. Cache the active formulary in TanStack Query and filter client-side (brand and salt). Order: favorites, then `usageCount`, then brand. Row shows brand, salt, form, strength, default dose.

Screens: formulary list + editor, Rx-group editor with inline taper steps, template editor. Palette entries and shell nav for those three. Editing a drug must not be wired to any visit table.

### Manual Test Checklist

1. First launch after upgrade shows the seeded inhaler list; a second launch does not duplicate rows.
2. Search `budesonide` and a brand fragment from the keyboard only (`Ctrl+K` is palette; formulary screen has its own filter that `Alt` is not required for — type in the formulary filter).
3. Save an Rx group whose prednisolone item has three taper steps; reopen and confirm order and durations.
4. Deactivate a drug; it disappears from autocomplete and remains in the database.
5. Add a Hindi device instruction on a drug and confirm it round-trips.

---

## Phase 3 — Visit pad

### Deliverables

Commands in `visits.rs`:

- `create_visit(patientId) -> Visit` — draft, empty JSON arrays, `visitDate` now
- `get_visit(id) -> VisitBundle` — visit row, vitals, spirometry rows, prescription items with taper steps, patient header
- `list_visits(patientId) -> VisitTimelineItem[]` — date desc, status, primary diagnosis label, item count
- `save_visit_draft(bundle) -> VisitBundle` — **rejected with `visitFinalized` if status is finalized**. One `IMMEDIATE` transaction replaces vitals (upsert), spirometry (replace the single working row), prescription items and taper steps (delete + insert), and the JSON/text columns. Sets `updatedAt`. Does not bump `usage_count`. Require `scoreType` if and only if `actOrCatScore` is non-null (both null, or both set)
- `copy_last_rx(visitId) -> VisitBundle` — same guard. Source is the latest **other finalized** visit of this patient that has at least one prescription item, by `visit_date`. If none, fall back to the latest other **draft** with items. If the target already has items, return `validation` unless `replace: true`. Copy items **and** `prescription_taper_steps` in the same transaction. Set `copiedFromVisitId`. Do not copy complaints, exam, or vitals
- `apply_rx_group(visitId, rxGroupId)` — append snapshot rows + expand `taper_steps_json` into taper tables; same finalized guard
- `apply_template(visitId, templateId)` — merge into the matching JSON/text field and increment `clinical_templates.usage_count`

**Layout:** two columns. Left (~280px): patient name, age/sex, UHID, allergies, chronic conditions, then the visit timeline (click loads that visit). Right: vitals strip, complaints, general exam text, 6-zone grid, spirometry (collapsed until `Alt+4` or a click), Rx builder, advice, labs, follow-up. Primary diagnosis is the row with `isPrimary`.

**Vitals:** BP, pulse, temp °F, weight kg, height cm, RBS, SpO2, Room-air vs O2 (`o2SupportLpm` 0 vs >0), RR, PEFR, mMRC 0–4, ACT **or** CAT (`scoreType` + one integer). BMI is display-only (`weight / (height/100)^2`), not stored. Suggested Rust ranges (spec is silent except mMRC): SpO2 0–100, ACT 5–25, CAT 0–40, pulse 20–250, systolic 50–260, diastolic 20–180, weight 0.5–400, height 30–250, temp 90–110 °F, RR 4–80, PEFR 30–900, O2 0–15. Empty fields stay null.

**Spirometry:** one editable record per visit in the UI even though the table allows many. Store pre/post FEV1 and FVC, pre %pred, ratio, interpretation. Compute `reversibilityPct = (post - pre) / pre * 100` only when both FEV1 values exist **and** `preFev1L > 0.0`. Otherwise store null.

**Rx row:** autocomplete on `Alt+5`, then dose, timing, duration days, device line, sort, delete. Taper disclosure edits steps inline. Applying a group appends. Dose presets from the shortcut map.

**Autosave:** Zustand `visitDraft` is the editing buffer. Hydrate from `get_visit`. Debounce 400ms `save_visit_draft`. Also flush on zone blur, timeline change, and `Ctrl+S`. Status text: `Saving` / `Saved`. Query key `['visit', id]`. New visit from the chart and from `Ctrl+Shift+N` (wire the chart button in this phase).

**Write queue:** one in-flight queue per open visit. Cancel the debounce and flush `save_visit_draft` to completion before `apply_rx_group`, `apply_template`, `copy_last_rx`, or `finalize_visit` (the last command arrives in Phase 4 and must use this same queue). No visit write runs beside another.

### Manual Test Checklist

1. Open a patient, start a visit, enter vitals including Room air then O2 at 2 L/min, mMRC, and an ACT score. Restart and confirm the draft returned.
2. `Alt+5`, pick a seeded inhaler, set `1-0-1` with `Ctrl+3`, add a three-step taper. `Esc` closes the drug list without clearing the row.
3. Finalize nothing yet. Create a second visit and `Ctrl+Shift+L`. Items and taper steps match the draft fallback. After one visit is finalized, copy on a newer draft prefers that finalized Rx over a later draft. Repeat with `replace` after editing one dose and confirm the warning path.
4. Apply the asthma Rx group. Deactivate or rename that drug in the formulary afterward and confirm the visit row still shows the old brand and strength.
5. Type Hindi advice, switch timeline and back, and confirm the advice is still there within one second of stopping typing.

---

## Phase 4 — Finalize, addenda, PDF

### Deliverables

- `finalize_visit(visitId)` — `IMMEDIATE`. Only from `draft`. Sets `status=finalized`, `finalizedAt`. Increments `formulary_drugs.usage_count` once per linked `formularyId` on that visit. Empty Rx is allowed. Idempotent call on an already finalized visit returns `validation`
- Every Phase 3 mutation (`save_visit_draft`, `copy_last_rx`, `apply_rx_group`, `apply_template`) already returns `visitFinalized`; re-check those paths
- `add_visit_addendum(visitId, note)` and `list_visit_addenda(visitId)` — note non-empty; allowed only after finalize; never updates clinical columns
- No delete of a finalized visit. Draft delete is out of scope unless a draft was created by mistake: `delete_draft_visit` is allowed **only** when `status=draft`, cascading child rows

Before layout code, confirm the exact `krilla` version and features on crates.io and pin them. `render_visit_pdf(visitId) -> { pdfBase64 }` is `async`: load the visit under the mutex, drop the guard, then `spawn_blocking` for krilla. Read `clinic_settings` with that load. Header and patient line use `NotoSans-Bold.ttf`; body uses Regular; Devanagari runs use Noto Sans Devanagari.

- Content box inset by the four margins
- Digital header **on:** doctor, qualifications, registration number, clinic name, address, phone, then a rule, then body
- Digital header **off:** no header block; body starts at `margin_top_mm` so a pre-printed letterhead can occupy that space
- Body: patient, UHID, age/sex, visit date, allergies; complaints; one vitals line (include SpO2 and O2 flow); exam summary from the six zones; diagnoses; numbered Rx with taper lines indented under the parent; advice; labs; follow-up; addenda if any
- Overflow starts a new page and repeats a one-line patient header
- A5 uses 9pt body, A4 uses 10pt

Preview: modal, `pdfjs-dist` from npm (bundled, offline) drawing the base64 blob. `Ctrl+P` opens it. Print writes `%LOCALAPPDATA%\PulmoEMR\print-cache\{visitId}_{timestamp_ms}.pdf` so a Windows viewer lock on the previous file does not block the next preview. On startup, prune `print-cache`: delete older PDFs, and skip any file that returns a sharing violation. Open the new file with `tauri-plugin-opener` (add the opener capability in this phase). The printed pixels are the PDF’s, not a styled web page. Changing margins and reopening preview must move the content. `finalize_visit` goes through the Phase 3 visit write queue (flush the draft first).

### Manual Test Checklist

1. Finalize a draft. Edit a dose afterward and confirm the UI shows the backend error and the row is unchanged after reload.
2. Add an addendum; reload; the addendum is listed and the Rx is unchanged.
3. Preview A4 with digital header on. Switch settings to A5, header off, `margin_top_mm` 40, preview again, and confirm a large blank top and no doctor block.
4. Put a Devanagari advice line on a **new** draft, finalize, preview, and confirm the glyphs are conjuncts, not scattered marks.
5. Open the PDF from the print action in the default Windows viewer and print one page onto plain paper.

---

## Phase 5 — Trends and document vault

### Deliverables

`get_patient_trends(patientId)` over **finalized** visits only, ordered by `visit_date` ascending. One payload:

- FEV1: `preFev1L`, `preFev1PctPred`, `postFev1L` from `spirometry_records`. If several rows exist for one visit, pick `ORDER BY rowid DESC LIMIT 1` (UUID v4 `id` is not time-ordered). The pad still writes one row
- PEFR, SpO2, `o2SupportLpm`, systolic, diastolic, weight from `visit_vitals`
- Omit nulls per series so gaps do not plot as zero

Chart with **uPlot** (small, canvas, offline): separate small charts for FEV1 liters, PEFR, SpO2, BP (two series), weight. Place the panel on the patient chart and as a palette action. No new global chord.

Attachments:

- `import_attachment(visitId, category, sourcePath)` is `async`. Category `CXR|HRCT|PFT|LAB|OTHER`. Hash and copy inside `spawn_blocking`, then take the mutex only to insert the row. Copy (do not move) into `attachments/{patient_id}/{visit_id}/{uuid}_{filename}`. Sanitize the disk filename: strip Windows forbidden characters (`<>:"/\|?*` and control chars), strip trailing dots and spaces, and keep the full path under `MAX_PATH`. Store the relative path, the original filename, mime, and SHA-256. Allow jpeg, png, webp, pdf only
- `list_attachments(patientId)` and `list_attachments_for_visit(visitId)`
- `delete_attachment(id)` removes the file and the row
- **Allowed after finalize.** Reports often arrive later; this does not change clinical columns. Spec does not say otherwise; see gaps
- Pick files with `tauri-plugin-dialog` (add the capability in this phase). Rust performs the copy. Display with `convertFileSrc` inside the Phase 1 asset scope

Viewer: two panes, category filter, images via `<img>` + `convertFileSrc`. Vault PDFs load through an IPC bytes command into the same pdf.js component (CSP stays without `asset:` on `connect-src`). Selecting two files shows them side by side (CXR vs HRCT is the intended use).

### Manual Test Checklist

1. Two finalized visits with FEV1, SpO2, BP, and weight show four dated points (or the series that were filled). A draft visit does not appear.
2. Import a PNG CXR and a PDF report on a finalized visit. Paths are under `%LOCALAPPDATA%\PulmoEMR\attachments\{patient}\{visit}\`. SQLite holds a relative path and a SHA-256, not a BLOB.
3. Side-by-side view shows the image and the PDF together. Restart and confirm both still open.
4. Delete one attachment and confirm the file and the row are both gone.
5. A file outside the PulmoEMR folder is not loadable as an image URL (asset scope).

---

## SPEC gaps (not silent)

These are unspecified in [`SPEC.md`](SPEC.md). The plan locks a default so phases stay aligned. Change the default before the phase that implements it if you disagree.

- Spec stops at the DDL. There is no phase list, no IPC names, no screen layout, and no shortcut list. This plan is the missing product contract.
- `app_local_data_dir()` does not equal `%LOCALAPPDATA%\PulmoEMR`. Clinic files use `local_data_dir()/PulmoEMR` so the spec path wins and WebView2 cache stays out of the record folder.
- DOB and age are both optional. Registration is valid when both are empty. Phone is not unique. Patients are never hard-deleted.
- BMI, °C, and an ICD-10 catalog are not in the schema. BMI is calculated in the UI. Temperature stays Fahrenheit. ICD is an optional string.
- Numeric ranges besides mMRC are not specified. Phase 3 uses the ranges listed there.
- Multiple `spirometry_records` per visit are legal. The pad edits one row. Trends pick one row per visit by `rowid DESC`.
- Copy Last Rx copies prescription lines and taper steps only. It prefers the latest other finalized visit that has lines, then falls back to a draft, and replaces only when asked. It does not copy complaints or vitals.
- `scoreType` is required exactly when an ACT/CAT number is present. Reversibility is stored only when pre-FEV1 is greater than zero.
- Print files are `{visitId}_{timestamp_ms}.pdf`. Vault PDF bytes come from IPC. `render_visit_pdf` and `import_attachment` are the only async commands.
- Finalize is allowed with an empty prescription. Formulary `usage_count` increments on finalize, not on each autosave. Template `usage_count` increments when the template is applied.
- Attachments and addenda are allowed after finalize. Clinical columns, vitals, spirometry, and prescription rows are not.
- Trends ignore drafts.
- `downloadBootstrapper` needs a network only when WebView2 is missing. A fully offline Windows 10 PC must already have the WebView2 runtime. That tension is in the spec; the plan does not switch to an embedded installer.
- krilla `/ActualText` copy-paste of Hindi is reliable in Chrome and Acrobat and weaker in some other viewers. On-screen shaping is still correct.
- No PIN, no audit user, no cloud backup, no SQLCipher until a post-MVP pass. The only reserved hook is `open_clinic_db`.
