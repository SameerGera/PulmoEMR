---
name: "Phase 5.5 plan amendment"
overview: "On approval, add Phase 5.5 to the existing PulmoEMR Master Plan only. Do not clone CARE, install packages, or restyle the app until a later Build Mode session."
todos:
  - id: "amend-master-plan"
    content: "Patch the PulmoEMR Master Plan: todo phase-5-5-care-ui, target tree, and the Phase 5.5 section. Do not implement the UI."
    status: pending
isProject: false
---

# Amend the PulmoEMR Master Plan with Phase 5.5

Approval edits only [`.cursor/plans/pulmoemr_master_plan_39ba56c0.plan.md`](.cursor/plans/pulmoemr_master_plan_39ba56c0.plan.md). No app code, no clone, no installs in that step.

Current frontend has no `@/` alias ([`tsconfig.json`](tsconfig.json) has no `paths`; [`vite.config.ts`](vite.config.ts) has no `resolve.alias`). [`src/index.css`](src/index.css) is Tailwind v4 via `@import "tailwindcss"` plus a slate canvas. The only UI primitive is [`src/components/ui/Autocomplete.tsx`](src/components/ui/Autocomplete.tsx). Print preview lives at [`src/features/visit/PrintPreview.tsx`](src/features/visit/PrintPreview.tsx) and [`src/features/visit/PdfCanvas.tsx`](src/features/visit/PdfCanvas.tsx), not `features/print/`.

## Edits to the plan file

- Frontmatter `overview`: one styling phase after the five build phases.
- `todos`: after `phase-5-vault`, add `phase-5-5-care-ui` — `Phase 5.5: CARE UI kit port and clutter-free clinical polish`.
- Target tree: add the P5.5 paths below. Leave the stale `features/print/PrintPreview.tsx` line corrected to the real visit paths so Build Mode does not create a second preview.
- Insert the section below after the Phase 5 checklist and before `## SPEC gaps`.

## Target tree lines to add

```
THIRD_PARTY_NOTICES.md                 P5.5
src/lib/utils.ts                       P5.5  cn() only
src/components/ui/button.tsx           P5.5
src/components/ui/badge.tsx            P5.5
src/components/ui/card.tsx             P5.5
src/components/ui/input.tsx            P5.5
src/components/ui/textarea.tsx         P5.5
src/components/ui/label.tsx            P5.5
src/components/ui/select.tsx           P5.5
src/components/ui/dialog.tsx           P5.5
src/components/ui/sheet.tsx            P5.5
src/components/ui/popover.tsx          P5.5
src/components/ui/command.tsx          P5.5
src/components/ui/tabs.tsx             P5.5
src/components/ui/table.tsx            P5.5
src/components/ui/collapsible.tsx      P5.5
src/components/ui/separator.tsx        P5.5
src/components/ui/Autocomplete.tsx     P2; restyle only in P5.5
```

## Section to insert

### Phase 5.5 — CARE UI Kit Port & Clutter-Free Clinical Polish

Style every existing screen in one pass, after Trends and Document Vault exist. Presentation only.

**Hard boundaries.** Do not edit `src-tauri/`, [`src/lib/ipc.ts`](src/lib/ipc.ts), or chord definitions in [`src/lib/shortcuts.ts`](src/lib/shortcuts.ts). Do not change [`src/features/visit/writeQueue.ts`](src/features/visit/writeQueue.ts), [`src/features/visit/persist.ts`](src/features/visit/persist.ts), or the 400 ms autosave / flush-before-mutation behavior. No test files, no `cargo test`, no `npm run dev`, no `tauri dev`, no browser. Gate is one `npx tsc --noEmit`. Skip `cargo check` because Rust is untouched.

**Fetch and cleanup.** Sparse shallow clone `ohcnetwork/care_fe` to `../.tmp_care_fe_ref` (sibling of this repo, not inside it). Checkout only `LICENSE`, `components.json`, `src/style/index.css`, `src/lib/utils.ts`, and `src/components/ui`. Write [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md) with CARE’s MIT copyright and license text. Copy only these primitives into `src/components/ui/`: `button`, `badge`, `card`, `input`, `textarea`, `label`, `select`, `dialog`, `sheet`, `popover`, `command`, `tabs`, `table`, `collapsible`, `separator`. Keep `Autocomplete.tsx`; restyle it with the same input/popover classes. Do not copy `components.json` into the repo.

Strip `react-i18next`, `CareIcon`, CARE hooks, and any `@media print` / `@page` rules. Replace non-Lucide icons with `lucide-react`. Adapt `cn` into [`src/lib/utils.ts`](src/lib/utils.ts) with no CARE imports.

**Aliases.** Wire `@/*` to `./src/*` in `tsconfig.json` (`compilerOptions.paths`) and `vite.config.ts` (`resolve.alias` via `fileURLToPath`). Copied primitives keep `@/lib/utils` and `@/components/ui/...`. Do not rewrite them to relative paths.

**Packages.** After the copy, install only packages the copied files actually import. Expected ceiling, drop any unused member: `clsx`, `tailwind-merge`, `class-variance-authority`, `cmdk`, `@radix-ui/react-slot`, `@radix-ui/react-dialog`, `@radix-ui/react-popover`, `@radix-ui/react-select`, `@radix-ui/react-tabs`, `@radix-ui/react-collapsible`, `@radix-ui/react-separator`, `@radix-ui/react-label`. Do not add `tailwindcss-animate`, `tw-animate-css`, or i18n. Tokens go in [`src/index.css`](src/index.css) with Tailwind v4 `@theme` (no `tailwind.config.js`). Canvas `bg-slate-50`, cards `bg-white border-slate-200`, text `text-slate-900` / `text-slate-500`, primary `teal-600`. `rose-600` and `amber-600` only for allergy badges and SpO2 under 94%.

**Cleanup.** Delete `../.tmp_care_fe_ref` in the same session. On Windows, clear read-only bits under `.git` (`attrib -R /S`) then `Remove-Item -Recurse -Force`. Confirm the directory is gone before handoff.

**Screen map.** Swap raw controls for the primitives. Do not change command names, payloads, or shortcut handlers.

- [`AppShell.tsx`](src/components/shell/AppShell.tsx): header buttons, wrapping nav, slate canvas. Window `keydown` still owns `Ctrl+K`, `Ctrl+N`, `Alt+1..6`, `Ctrl+1..8`, `Ctrl+S`, `Ctrl+Enter`, `Ctrl+P`. Radix `onEscapeKeyDown` closes only the top sheet/dialog and must not `preventDefault` on modifier chords.
- [`CommandPalette.tsx`](src/components/shell/CommandPalette.tsx): `Command` inside a `Dialog`. Same patient search and actions.
- [`PatientRegistry.tsx`](src/features/patients/PatientRegistry.tsx): `Table`. [`PatientChart.tsx`](src/features/patients/PatientChart.tsx): `Card`, allergy `Badge`s, embedded [`TrendPanel.tsx`](src/features/trends/TrendPanel.tsx). [`PatientForm.tsx`](src/features/patients/PatientForm.tsx): `Sheet` from the existing form mode.
- [`FormularyScreen.tsx`](src/features/formulary/FormularyScreen.tsx), [`RxGroupsScreen.tsx`](src/features/rx-groups/RxGroupsScreen.tsx), [`TemplatesScreen.tsx`](src/features/templates/TemplatesScreen.tsx), [`SettingsScreen.tsx`](src/features/settings/SettingsScreen.tsx): `Card`, `Input`, `Textarea`, `Label`, `Select`, `Button`.
- [`PrintPreview.tsx`](src/features/visit/PrintPreview.tsx) / [`PdfCanvas.tsx`](src/features/visit/PdfCanvas.tsx): `Dialog`. [`DocumentVault.tsx`](src/features/vault/DocumentVault.tsx): `Tabs` or category `Select`, two `Card` panes. [`ImportAttachment.tsx`](src/features/vault/ImportAttachment.tsx): `Select` + `Button`.

**Visit pad** ([`VisitPad.tsx`](src/features/visit/VisitPad.tsx)), same draft fields:

- Sticky bar: name, age/sex, UHID, rose allergy badges on the left; `Copy Last Rx`, `Preview PDF`, teal `Finalize`, and `Saving` / `Saved` on the right.
- One horizontal vitals row with unit suffixes. SpO2 under 94 uses `rose-600` on that value only.
- Chief-complaint chips: Cough, Dyspnea, Wheeze, Fever, Chest pain. Duration chips: `3d`, `5d`, `1w`, `2w`, `1m`. Diagnosis chips: Asthma, COPD, URTI, Allergic rhinitis, Acute bronchitis. They only append the existing complaint/diagnosis objects.
- Each Rx row: frequency chips matching the dose strings (`1-0-0`, `0-0-1`, `1-0-1`, `1-1-1`, `BD`, `TDS`, `SOS`, `HS`), timing chips `AC` / `PC` / `HS`, duration chips `3` / `5` / `7` / `14` days. `+ Taper` and `+ Note` stay closed unless that row already has steps or a device line.
- Respiratory exam is a `Collapsible`, closed by default, with a one-line summary when closed. Header action *Normal BAE, No added sounds* sets air entry `equal` and every zone to vesicular / none / empty note. `Alt+3` opens it. Spirometry stays closed unless a value is present or `Alt+4` fires.
- `Sheet`s for addenda, quick patient edit, and the Rx-group / template picker. They call the existing save, apply, and addendum functions. The pad stays mounted underneath.

### Manual Test Checklist

1. Registry, chart, visit pad, formulary, Rx groups, templates, settings, print preview, trends, and documents fit a 1280×800 window without a clipped header or a horizontal page scroll.
2. With a sheet or the command palette open, `Ctrl+K`, `Ctrl+N`, `Alt+1..6`, and dose `Ctrl+1..8` still do what they did. `Esc` closes the top overlay only and does not quit the app.
3. A complaint chip plus `5d`, a diagnosis chip, and an Rx frequency chip fill the draft. The lung grid stays collapsed until the normal-exam control or `Alt+3`. Taper and device note stay hidden until opened or already filled. SpO2 `93` is rose; `94` is not.
4. Typing advice still shows `Saving` then `Saved` within about a second. Switching visits does not drop that text. Finalize and copy-last-Rx still flush the draft first.
5. `../.tmp_care_fe_ref` is gone. `THIRD_PARTY_NOTICES.md` names CARE and the MIT license.
