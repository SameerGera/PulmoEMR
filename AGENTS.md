# AGENTS.md — PulmoEMR Execution Rules

## Source of Truth & Scope
- Read `SPEC.md` before planning. Stay strictly within the active Phase; never scaffold future phases.
- Keep `AGENTS.md` constraints active without repeating them in responses.

## Architecture Invariants
- **No frontend SQL:** Never install or use `tauri-plugin-sql`. All SQLite logic lives in `src-tauri/src/db/` via `rusqlite` (`bundled`).
- **Rust errors:** Single `AppError` enum (`thiserror`) serialized over IPC. No `.unwrap()` / `.expect()` in command handlers.
- **Backend validation:** Enforce required fields, valid enums, sequential UHID generation (`MAX` inside an `IMMEDIATE` transaction, never `COUNT(*)`), and finalized-visit immutability in Rust.
- **IPC typing:** TS `strict: true` (no `any`). Mirror Rust `#[serde(rename_all = "camelCase")]` structs 1:1 in `src/lib/ipc.ts`.
- **UTF-8:** Never add ASCII-only regex restrictions to patient or clinical text fields.
- **UI:** Dense, clean clinical layout (slate/white/teal), keyboard-first (`Enter`, `Tab`, `Esc`), zero marketing copy.

## Low-Usage & Verification Policy (STRICT)
- **NO automated tests:** Do NOT write unit, integration, or E2E test files. Do NOT run `cargo test`, Vitest, Jest, or Playwright.
- **NO browser or runtime verification:** Do NOT start `npm run dev`, `npm run tauri dev`, or open/inspect any browser or WebView. The user runs all runtime and UI testing manually.
- **Minimal tool calls:** Read only relevant files, batch edits, avoid speculative refactors, and keep explanations terse.
- **Compile-only gate:** After edits, run at most ONE pass of `cargo check` (in `src-tauri/`) and `npx tsc --noEmit`. If errors appear, fix them directly without runaway retries. Do NOT run full release/installer bundles.
- **Handoff:** End every implementation turn with:
  1. Files created/modified (bulleted list).
  2. A concise 3–5 step **Manual Test Checklist** for the user to run in `npm run tauri dev`.