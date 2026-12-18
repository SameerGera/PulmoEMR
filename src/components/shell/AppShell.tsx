import { useQuery } from "@tanstack/react-query";
import { CircleHelp, Search, Settings, UserPlus } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import { FormularyScreen } from "../../features/formulary/FormularyScreen";
import { VisitPad } from "../../features/visit/VisitPad";
import { PatientChart } from "../../features/patients/PatientChart";
import { PatientForm } from "../../features/patients/PatientForm";
import { PatientRegistry } from "../../features/patients/PatientRegistry";
import { RxGroupsScreen } from "../../features/rx-groups/RxGroupsScreen";
import { SettingsScreen } from "../../features/settings/SettingsScreen";
import { TemplatesScreen } from "../../features/templates/TemplatesScreen";
import { TrendPanel } from "../../features/trends/TrendPanel";
import { DocumentVault } from "../../features/vault/DocumentVault";
import { getClinicSettings, getCloudBackupStatus, runCloudBackup } from "../../lib/ipc";
import { SHORTCUTS, isBackChord, isDismissChord, isNewPatientChord, isPaletteChord, isSaveChord, isSettingsChord } from "../../lib/shortcuts";
import { flushPersist } from "../../features/visit/persist";
import { useShell } from "../../stores/shell";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Toaster } from "@/components/ui/toast";
import { CommandPalette } from "./CommandPalette";

export function AppShell() {
  const view = useShell((state) => state.view);
  const paletteOpen = useShell((state) => state.paletteOpen);
  const formMode = useShell((state) => state.formMode);
  const openPalette = useShell((state) => state.openPalette);
  const closePalette = useShell((state) => state.closePalette);
  const openCreate = useShell((state) => state.openCreate);
  const closeForm = useShell((state) => state.closeForm);
  const showRegistry = useShell((state) => state.showRegistry);
  const showSettings = useShell((state) => state.showSettings);
  const showFormulary = useShell((state) => state.showFormulary);
  const showRxGroups = useShell((state) => state.showRxGroups);
  const showTemplates = useShell((state) => state.showTemplates);
  const showTrends = useShell((state) => state.showTrends);
  const showVault = useShell((state) => state.showVault);
  const patientId = useShell((state) => state.patientId);
  const [helpOpen, setHelpOpen] = useState(false);
  const saverRef = useRef<(() => void) | null>(null);
  const autoBackupStarted = useRef(false);
  const settings = useQuery({ queryKey: ["settings"], queryFn: getClinicSettings });
  const clinicName = settings.data?.clinicName.trim() || "PulmoEMR";
  const navClass = (active: boolean) =>
    `rounded-full px-2.5 py-1 text-xs transition-colors duration-150 ${active ? "bg-white text-teal-800 shadow-xs" : "text-slate-600 hover:text-slate-900"}`;

  const registerSaver = useCallback((saver: (() => void) | null) => {
    saverRef.current = saver;
  }, []);

  useEffect(() => {
    if (autoBackupStarted.current) {
      return;
    }
    autoBackupStarted.current = true;
    void getCloudBackupStatus()
      .then((status) => {
        if (!status.connectedEmail || !status.hasSavedPassphrase || !status.autoBackupEnabled) {
          return;
        }
        const last = status.lastBackupAt ? Date.parse(status.lastBackupAt) : Number.NaN;
        if (Number.isFinite(last) && Date.now() - last < 24 * 60 * 60 * 1000) {
          return;
        }
        return runCloudBackup(null);
      })
      .catch(() => undefined);
  }, []);

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (isPaletteChord(event)) {
        event.preventDefault();
        event.stopPropagation();
        openPalette();
        return;
      }
      if (isNewPatientChord(event)) {
        event.preventDefault();
        event.stopPropagation();
        openCreate();
        return;
      }
      if (isSettingsChord(event)) {
        event.preventDefault();
        event.stopPropagation();
        showSettings();
        return;
      }
      if (isSaveChord(event)) {
        if (saverRef.current) {
          event.preventDefault();
          event.stopPropagation();
          saverRef.current();
        }
        return;
      }
      if (isDismissChord(event) || isBackChord(event)) {
        if (event.defaultPrevented) {
          return;
        }
        if (helpOpen) {
          event.preventDefault();
          event.stopPropagation();
          setHelpOpen(false);
          return;
        }
        if (formMode) {
          event.preventDefault();
          event.stopPropagation();
          closeForm();
          return;
        }
        if (paletteOpen) {
          event.preventDefault();
          event.stopPropagation();
          closePalette();
          return;
        }
        if (overlayOpen()) {
          return;
        }
        if (isDismissChord(event) && isEditableTarget(document.activeElement)) {
          event.preventDefault();
          event.stopPropagation();
          document.activeElement.blur();
          return;
        }
        event.preventDefault();
        event.stopPropagation();
        void navigateBack();
      }
    }
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [closeForm, closePalette, formMode, helpOpen, openCreate, openPalette, paletteOpen, showSettings]);

  return (
    <div className="flex h-full flex-col bg-slate-50">
      <header className="flex min-h-12 flex-wrap items-center gap-2 border-b border-slate-200 bg-white px-3 py-1.5">
        <div className="min-w-0 shrink truncate text-sm font-semibold text-teal-800">{clinicName}</div>
        <nav className="flex flex-wrap items-center gap-0.5 rounded-full bg-slate-100 p-0.5">
          <button type="button" onClick={showRegistry} className={navClass(view === "registry" || view === "patient" || view === "visit")}>Registry</button>
          <button type="button" onClick={showFormulary} className={navClass(view === "formulary")}>Formulary</button>
          <button type="button" onClick={showRxGroups} className={navClass(view === "rxGroups")}>Rx groups</button>
          <button type="button" onClick={showTemplates} className={navClass(view === "templates")}>Templates</button>
          <button type="button" onClick={showTrends} className={navClass(view === "trends")}>Trends</button>
          <button type="button" onClick={showVault} className={navClass(view === "vault")}>Documents</button>
        </nav>
        <div className="ml-auto flex flex-wrap items-center gap-1.5">
          <button type="button" onClick={openPalette} className="inline-flex items-center gap-1 rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-xs text-slate-600 transition-colors duration-150 hover:bg-white">
            <Search size={14} aria-hidden />
            Search
            <span className="text-slate-400">Ctrl+K</span>
          </button>
          <Button type="button" size="sm" onClick={openCreate}>
            <UserPlus size={14} aria-hidden />
            New patient
          </Button>
          <button type="button" onClick={showSettings} className={`inline-flex items-center gap-1 rounded px-2 py-1 text-sm ${view === "settings" ? "bg-teal-50 text-teal-800" : "text-slate-700"}`}>
            <Settings size={14} aria-hidden />
            Settings
          </button>
          <button type="button" aria-label="Keyboard shortcuts" onClick={() => setHelpOpen(true)} className="rounded p-1 text-slate-500 transition-colors duration-150 hover:bg-slate-100">
            <CircleHelp size={16} />
          </button>
        </div>
      </header>
      <main className="flex min-h-0 flex-1 flex-col">
        {view === "registry" ? <PatientRegistry /> : null}
        {view === "patient" ? <PatientChart /> : null}
        {view === "visit" ? <VisitPad registerSaver={registerSaver} saveEnabled={formMode === null} /> : null}
        {view === "settings" ? (
          <SettingsScreen registerSaver={registerSaver} saveEnabled={formMode === null} />
        ) : null}
        {view === "formulary" ? (
          <FormularyScreen registerSaver={registerSaver} saveEnabled={formMode === null} />
        ) : null}
        {view === "rxGroups" ? (
          <RxGroupsScreen registerSaver={registerSaver} saveEnabled={formMode === null} />
        ) : null}
        {view === "templates" ? (
          <TemplatesScreen registerSaver={registerSaver} saveEnabled={formMode === null} />
        ) : null}
        {view === "trends" ? (
          <div className="min-h-0 flex-1 overflow-auto bg-slate-50 p-4">
            <TrendPanel patientId={patientId} />
          </div>
        ) : null}
        {view === "vault" ? <DocumentVault /> : null}
      </main>
      {paletteOpen ? <CommandPalette /> : null}
      {formMode ? <PatientForm registerSaver={registerSaver} /> : null}
      <Dialog open={helpOpen} onOpenChange={setHelpOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Keyboard shortcuts</DialogTitle>
          </DialogHeader>
          <ul className="max-h-80 space-y-1 overflow-auto px-3 py-2 text-sm">
            {SHORTCUTS.map((shortcut) => (
              <li key={shortcut.id} className="flex justify-between gap-3">
                <span className="text-slate-500">{shortcut.label}</span>
                <span className="font-medium text-slate-900">{shortcut.chord}</span>
              </li>
            ))}
          </ul>
        </DialogContent>
      </Dialog>
      <Toaster />
    </div>
  );
}

function overlayOpen(): boolean {
  return Boolean(
    document.querySelector("[data-slot='dialog-content'], [data-slot='sheet-content'], [data-slot='popover-content'], [role='listbox']"),
  );
}

function isEditableTarget(target: Element | null): target is HTMLElement {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || target.isContentEditable;
}

async function navigateBack(): Promise<void> {
  const shell = useShell.getState();
  if (shell.view === "visit") {
    await flushPersist();
    if (shell.patientId) {
      shell.showPatient(shell.patientId);
    } else {
      shell.showRegistry();
    }
    return;
  }
  if (shell.view === "patient") {
    shell.showRegistry();
    return;
  }
  if (shell.view === "trends" || shell.view === "vault") {
    if (shell.patientId) {
      shell.showPatient(shell.patientId);
    } else {
      shell.showRegistry();
    }
    return;
  }
  if (shell.view !== "registry") {
    shell.showRegistry();
  }
}
