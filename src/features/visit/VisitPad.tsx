import { useQuery } from "@tanstack/react-query";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Autocomplete } from "../../components/ui/Autocomplete";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { toast } from "@/components/ui/toast";
import { openPath } from "@tauri-apps/plugin-opener";
import {
  addVisitAddendum,
  ageLabel,
  applyRxGroup,
  applyTemplate,
  asIpcError,
  copyLastRx,
  deleteDraftVisit,
  finalizeVisit,
  getVisit,
  listFormulary,
  listRxGroups,
  listTemplates,
  listVisitAddenda,
  listVisits,
  printVisitPdf,
  renderVisitPdf,
  type FormularyDrug,
  type PrescriptionItem,
  type RespiratoryExam,
  type Spirometry,
  type TaperStep,
  type Visit,
  type VisitBundle,
  type Vitals,
  type ZoneFinding,
  type ZoneKey,
} from "../../lib/ipc";
import { DOSE_PRESETS, altSection, dosePresetDigit, isCopyLastRxChord, isFinalizeChord, isNewVisitChord, isPrintChord } from "../../lib/shortcuts";
import { useShell } from "../../stores/shell";
import { useVisitDraft } from "../../stores/visitDraft";
import { ImportAttachment } from "../vault/ImportAttachment";
import { PrintPreview } from "./PrintPreview";
import { ScoreCalculators } from "./ScoreCalculators";
import { adoptBundle, flushPersist, schedulePersist } from "./persist";
import { startDraftVisit } from "./startVisit";

const ZONES: readonly ZoneKey[] = ["RUL", "RML", "RLL", "LUL", "Lingular", "LLL"];
const field = "w-full rounded-md border border-slate-300 bg-slate-50/70 px-2 py-1 text-sm outline-none focus:bg-white disabled:bg-slate-100";

const EMPTY_SPIRO: Spirometry = {
  id: "",
  preFev1L: null,
  preFev1PctPred: null,
  preFvcL: null,
  preRatioPct: null,
  postFev1L: null,
  postFvcL: null,
  reversibilityPct: null,
  interpretation: "",
};

function editBundle(recipe: (bundle: VisitBundle) => VisitBundle) {
  useVisitDraft.getState().edit(recipe);
}

function editVisit(recipe: (visit: Visit) => Visit) {
  editBundle((bundle) => ({ ...bundle, visit: recipe(bundle.visit) }));
}

function editVitals(patch: Partial<Vitals>) {
  editBundle((bundle) => ({ ...bundle, vitals: { ...bundle.vitals, ...patch } }));
}

function editSpiro(patch: Partial<Spirometry>) {
  editBundle((bundle) => ({
    ...bundle,
    spirometry: { ...EMPTY_SPIRO, ...bundle.spirometry, ...patch },
  }));
}

function focusWithin(id: string) {
  const root = document.getElementById(id);
  const target = root?.querySelector("input, select, textarea");
  if (target instanceof HTMLElement) {
    target.focus();
  }
}

function moveToNextField(current: HTMLElement) {
  const root = document.getElementById("visit-pad");
  if (!root) {
    return;
  }
  const fields = Array.from(root.querySelectorAll("input, select, textarea")).filter(
    (node): node is HTMLElement => node instanceof HTMLElement && !node.hasAttribute("disabled"),
  );
  const next = fields[fields.indexOf(current) + 1];
  next?.focus();
}

function bmi(weight: number | null, height: number | null): string {
  if (weight === null || height === null || height <= 0) {
    return "—";
  }
  const value = weight / (height / 100) ** 2;
  return Number.isFinite(value) ? value.toFixed(1) : "—";
}

function parseNumber(raw: string): number | null | undefined {
  const trimmed = raw.trim();
  if (!trimmed) {
    return null;
  }
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

export function VisitPad({
  registerSaver,
  saveEnabled,
}: {
  registerSaver: (saver: (() => void) | null) => void;
  saveEnabled: boolean;
}) {
  const patientId = useShell((state) => state.patientId);
  const visitId = useShell((state) => state.visitId);
  const showVisit = useShell((state) => state.showVisit);
  const showPatient = useShell((state) => state.showPatient);
  const openEdit = useShell((state) => state.openEdit);
  const bundle = useVisitDraft((state) => state.bundle);
  const saveState = useVisitDraft((state) => state.saveState);
  const saveMessage = useVisitDraft((state) => state.saveMessage);
  const dirty = useVisitDraft((state) => state.dirty);
  const revision = useVisitDraft((state) => state.revision);
  const [spiroOpen, setSpiroOpen] = useState(false);
  const [lungsOpen, setLungsOpen] = useState(false);
  const [rxQuery, setRxQuery] = useState("");
  const [copyMessage, setCopyMessage] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [preview, setPreview] = useState<string | null>(null);
  const previewRef = useRef<string | null>(null);
  previewRef.current = preview;
  const [printing, setPrinting] = useState(false);
  const [addendum, setAddendum] = useState("");
  const [addendaOpen, setAddendaOpen] = useState(false);
  const [groupSheet, setGroupSheet] = useState(false);
  const [noteRows, setNoteRows] = useState<string[]>([]);

  const visitQuery = useQuery({
    queryKey: ["visit", visitId],
    queryFn: () => getVisit(visitId ?? ""),
    enabled: Boolean(visitId),
  });
  const timeline = useQuery({
    queryKey: ["visits", patientId],
    queryFn: () => listVisits(patientId ?? ""),
    enabled: Boolean(patientId),
  });
  const catalog = useQuery({
    queryKey: ["formulary", "active"],
    queryFn: () => listFormulary("", false, false, 500),
  });
  const groups = useQuery({
    queryKey: ["rx-groups", ""],
    queryFn: () => listRxGroups(""),
  });
  const templates = useQuery({
    queryKey: ["templates", null],
    queryFn: () => listTemplates(null),
  });
  const addenda = useQuery({
    queryKey: ["addenda", visitId],
    queryFn: () => listVisitAddenda(visitId ?? ""),
    enabled: Boolean(visitId) && bundle?.visit.status === "finalized",
  });

  useEffect(() => {
    const local = useVisitDraft.getState().bundle;
    if (local && visitId && local.visit.id !== visitId) {
      useVisitDraft.getState().clear();
    }
  }, [visitId]);

  useEffect(() => {
    if (!visitQuery.data || visitQuery.data.visit.id !== visitId) {
      return;
    }
    const local = useVisitDraft.getState();
    if (local.bundle?.visit.id === visitId) {
      return;
    }
    local.hydrate(visitQuery.data);
  }, [visitQuery.data, visitId]);

  useEffect(() => {
    if (dirty) {
      schedulePersist();
    }
  }, [dirty, revision]);

  useEffect(() => {
    return () => {
      void flushPersist();
    };
  }, [visitId]);

  useEffect(() => {
    if (!saveEnabled) {
      return;
    }
    registerSaver(() => {
      void flushPersist();
    });
    return () => registerSaver(null);
  }, [registerSaver, saveEnabled, visitId]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      const shell = useShell.getState();
      if (shell.view !== "visit" || shell.paletteOpen || shell.formMode) {
        return;
      }
      const section = altSection(event);
      if (section) {
        event.preventDefault();
        if (section === 3) {
          setLungsOpen(true);
        }
        if (section === 4) {
          setSpiroOpen(true);
        }
        const target: Record<number, string> = {
          1: "visit-complaints",
          2: "visit-vitals",
          3: "visit-lungs",
          4: "visit-spiro",
          5: "visit-rx",
          6: "visit-advice",
        };
        const id = target[section];
        if (id) {
          requestAnimationFrame(() => focusWithin(id));
        }
        return;
      }
      if (isNewVisitChord(event)) {
        event.preventDefault();
        const id = shell.patientId;
        if (!id) {
          return;
        }
        void flushPersist()
          .then(() => startDraftVisit(id))
          .then(() => setActionError(null))
          .catch((error: unknown) => setActionError(asIpcError(error).message));
        return;
      }
      if (isFinalizeChord(event)) {
        event.preventDefault();
        void finalize();
        return;
      }
      if (isPrintChord(event)) {
        event.preventDefault();
        void openPreview();
        return;
      }
      if (event.key === "Escape" && previewRef.current) {
        event.preventDefault();
        event.stopPropagation();
        setPreview(null);
        return;
      }
      if (isCopyLastRxChord(event)) {
        event.preventDefault();
        const id = shell.visitId;
        const status = useVisitDraft.getState().bundle?.visit.status;
        if (!id || status !== "draft") {
          return;
        }
        void flushPersist()
          .then(() => copyLastRx(id, false))
          .then((saved) => {
            adoptBundle(saved);
            toast("Copied Last Rx");
            setCopyMessage(null);
          })
          .catch((error: unknown) => setCopyMessage(asIpcError(error).message));
        return;
      }
      const dose = dosePresetDigit(event);
      const active = document.activeElement;
      if (dose && active instanceof HTMLInputElement && active.dataset.doseField === "1") {
        const preset = DOSE_PRESETS[dose];
        const itemId = active.dataset.itemId;
        if (preset && itemId) {
          event.preventDefault();
          editBundle((current) => ({
            ...current,
            items: current.items.map((item) => (item.id === itemId ? { ...item, dosagePattern: preset } : item)),
          }));
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const queryClient = useQueryClient();

  async function finalize() {
    const id = useShell.getState().visitId;
    const status = useVisitDraft.getState().bundle?.visit.status;
    if (!id || status !== "draft") {
      return;
    }
    const current = useVisitDraft.getState().bundle;
    if (current && isBlankVisit(current)) {
      const message = "Add at least a complaint, diagnosis, or prescription before finalizing.";
      toast(message, "error");
      setActionError(message);
      return;
    }
    try {
      await flushPersist();
      adoptBundle(await finalizeVisit(id));
      toast("Visit finalized");
      setActionError(null);
    } catch (error) {
      const ipc = asIpcError(error);
      toast(ipc.message, "error");
      setActionError(ipc.message);
    }
  }

  async function openPreview() {
    const id = useShell.getState().visitId;
    if (!id) {
      return;
    }
    try {
      await flushPersist();
      const file = await renderVisitPdf(id);
      setPreview(file.pdfBase64);
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function printCurrent() {
    const id = useShell.getState().visitId;
    if (!id) {
      return;
    }
    setPrinting(true);
    try {
      const file = await printVisitPdf(id);
      await openPath(file.path);
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    } finally {
      setPrinting(false);
    }
  }

  async function removeDraft() {
    const id = useShell.getState().visitId;
    const patient = useShell.getState().patientId;
    if (!id || !patient || !window.confirm("Delete this draft visit?")) {
      return;
    }
    try {
      await deleteDraftVisit(id);
      useVisitDraft.getState().clear();
      showPatient(patient);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function saveAddendum() {
    const id = useShell.getState().visitId;
    if (!id || !addendum.trim()) {
      return;
    }
    try {
      await addVisitAddendum(id, addendum.trim());
      setAddendum("");
      await queryClient.invalidateQueries({ queryKey: ["addenda", id] });
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function beginVisit() {
    if (!patientId) {
      return;
    }
    try {
      await flushPersist();
      await startDraftVisit(patientId);
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function copyRx(replace: boolean) {
    if (!visitId || bundle?.visit.status !== "draft") {
      return;
    }
    try {
      await flushPersist();
      adoptBundle(await copyLastRx(visitId, replace));
      toast(replace ? "Prescription replaced" : "Copied Last Rx");
      setCopyMessage(null);
    } catch (error) {
      setCopyMessage(asIpcError(error).message);
    }
  }

  async function useGroup(id: string) {
    if (!visitId || !id) {
      return;
    }
    try {
      await flushPersist();
      adoptBundle(await applyRxGroup(visitId, id));
      toast("Rx Group applied");
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function useTemplate(id: string) {
    if (!visitId || !id) {
      return;
    }
    try {
      await flushPersist();
      adoptBundle(await applyTemplate(visitId, id));
      setActionError(null);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  async function openTimeline(id: string) {
    if (!patientId || id === visitId) {
      return;
    }
    try {
      await flushPersist();
      showVisit(patientId, id);
    } catch (error) {
      setActionError(asIpcError(error).message);
    }
  }

  if (!patientId || !visitId) {
    return <p className="p-4 text-sm text-slate-500">No visit selected</p>;
  }
  if (visitQuery.error && (!bundle || bundle.visit.id !== visitId)) {
    return <p className="p-4 text-sm text-red-700">{asIpcError(visitQuery.error).message}</p>;
  }
  if (visitQuery.isLoading || !bundle || bundle.visit.id !== visitId) {
    return <p className="p-4 text-sm text-slate-500">Loading visit</p>;
  }

  const readOnly = bundle.visit.status !== "draft";
  const patient = bundle.patient;
  const needle = rxQuery.trim().toLowerCase();
  const matches = (catalog.data ?? [])
    .filter((drug) => {
      if (!needle) {
        return true;
      }
      return drug.brandName.toLowerCase().includes(needle) || drug.genericSalt.toLowerCase().includes(needle);
    })
    .slice(0, 12);

  return (
    <div className="flex min-h-0 flex-1 bg-slate-50">
      <aside className="w-[280px] shrink-0 overflow-auto border-r border-slate-200 bg-white p-3">
        <h1 className="text-sm font-semibold text-slate-900">{patient.fullName}</h1>
        <p className="text-sm text-slate-700">
          {ageLabel(patient.ageYears, patient.dob)} / {patient.sex}
        </p>
        <p className="text-xs text-slate-500">{patient.uhid}</p>
        <p className="mt-2 text-xs text-slate-500">Allergies</p>
        <p className="text-sm text-slate-900">{patient.allergiesText || "—"}</p>
        <p className="mt-2 text-xs text-slate-500">Chronic conditions</p>
        <p className="text-sm text-slate-900">{patient.chronicConditionsText || "—"}</p>
        <Button type="button" size="sm" className="mt-3" onClick={() => void beginVisit()}>
          New visit
        </Button>
        <ul className="mt-3 space-y-1">
          {(timeline.data ?? []).map((item) => (
            <li key={item.id}>
              <button
                type="button"
                onClick={() => void openTimeline(item.id)}
                className={`w-full rounded px-2 py-1 text-left text-sm ${item.id === visitId ? "bg-teal-50 text-teal-900" : "text-slate-800"}`}
              >
                <span className="block">{item.visitDate.replace("T", " ").replace("Z", "")}</span>
                <span className="block text-xs text-slate-500">
                  {item.status} · {item.primaryDiagnosis || "No diagnosis"} · {item.itemCount} Rx
                </span>
              </button>
            </li>
          ))}
        </ul>
      </aside>
      <div
        id="visit-pad"
        className="min-w-0 flex-1 overflow-auto bg-slate-50 p-3"
        onKeyDown={(event) => {
          if (event.key !== "Enter" || event.shiftKey || event.altKey || event.ctrlKey || event.metaKey) {
            return;
          }
          if (!(event.target instanceof HTMLInputElement)) {
            return;
          }
          event.preventDefault();
          moveToNextField(event.target);
        }}
      >
        <div className="sticky top-0 z-10 mb-3 flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200/90 bg-white/95 px-3 py-2 shadow-xs">
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => {
              const id = useShell.getState().patientId;
              void flushPersist().then(() => {
                if (id) {
                  showPatient(id);
                }
              });
            }}
          >
            ← Patient History
          </Button>
          <div className="min-w-0">
            <p className="truncate text-sm font-semibold text-slate-900">
              {patient.fullName} · {ageLabel(patient.ageYears, patient.dob)} / {patient.sex} · {patient.uhid}
            </p>
            <div className="mt-1 flex flex-wrap gap-1">
              {patient.allergiesText.split(/[,;]/).map((item) => item.trim()).filter(Boolean).map((item) => (
                <Badge key={item} variant="allergy">{item}</Badge>
              ))}
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <Button type="button" size="sm" variant="outline" onClick={() => openEdit()}>Edit patient</Button>
            <Button type="button" size="sm" variant="outline" disabled={readOnly} onClick={() => void copyRx(false)}>Copy Last Rx</Button>
            {bundle.visit.status === "finalized" ? <Button type="button" size="sm" variant="outline" onClick={() => setAddendaOpen(true)}>Addenda</Button> : null}
            <Button type="button" size="sm" variant="outline" onClick={() => void openPreview()}>Preview PDF</Button>
            {bundle.visit.status === "draft" ? <Button type="button" size="sm" onClick={() => void finalize()}>Finalize</Button> : null}
            <span className="text-xs text-slate-500">{saveState === "saving" ? "Saving" : saveState === "saved" ? "Saved" : saveState === "error" ? saveMessage : bundle.visit.status}</span>
          </div>
        </div>
        {actionError ? <p className="mb-2 text-sm text-rose-600">{actionError}</p> : null}
        <div className="mb-2 flex flex-wrap gap-2">
          <ImportAttachment visitId={bundle.visit.id} />
          {bundle.visit.status === "draft" ? (
            <button type="button" onClick={() => void removeDraft()} className="rounded border border-slate-300 px-2 py-1 text-sm">
              Delete draft
            </button>
          ) : null}
        </div>

        <section id="visit-vitals" className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <h2 className="mb-2 text-xs font-semibold uppercase text-slate-500">Vitals</h2>
          <div className="flex flex-wrap gap-2 [&>*]:w-[7.5rem]">
            <Num label="Systolic mmHg" value={bundle.vitals.bpSystolic} disabled={readOnly} onChange={(value) => editVitals({ bpSystolic: value })} />
            <Num label="Diastolic mmHg" value={bundle.vitals.bpDiastolic} disabled={readOnly} onChange={(value) => editVitals({ bpDiastolic: value })} />
            <Num label="Pulse /min" value={bundle.vitals.pulseBpm} disabled={readOnly} onChange={(value) => editVitals({ pulseBpm: value })} />
            <Num label="Temp °F" value={bundle.vitals.tempF} disabled={readOnly} onChange={(value) => editVitals({ tempF: value })} />
            <Num label="Weight kg" value={bundle.vitals.weightKg} disabled={readOnly} onChange={(value) => editVitals({ weightKg: value })} />
            <Num label="Height cm" value={bundle.vitals.heightCm} disabled={readOnly} onChange={(value) => editVitals({ heightCm: value })} />
            <label className="flex flex-col gap-0.5 text-xs text-slate-500">
              BMI
              <span className="px-2 py-1 text-sm text-slate-900">{bmi(bundle.vitals.weightKg, bundle.vitals.heightCm)}</span>
            </label>
            <Num label="SpO2 %" value={bundle.vitals.spo2Pct} disabled={readOnly} warn={bundle.vitals.spo2Pct !== null && bundle.vitals.spo2Pct < 94} onChange={(value) => editVitals({ spo2Pct: value })} />
            <Num label="RR" value={bundle.vitals.respRate} disabled={readOnly} onChange={(value) => editVitals({ respRate: value })} />
            <Num label="PEFR L/min" value={bundle.vitals.pefrLpm} disabled={readOnly} onChange={(value) => editVitals({ pefrLpm: value })} />
            <Num label="RBS mg/dL" value={bundle.vitals.rbsMgdl} disabled={readOnly} onChange={(value) => editVitals({ rbsMgdl: value })} />
            <label className="flex flex-col gap-0.5 text-xs text-slate-500">
              mMRC
              <select
                className={field}
                disabled={readOnly}
                value={bundle.vitals.mmrcGrade ?? ""}
                onChange={(event) => editVitals({ mmrcGrade: event.target.value === "" ? null : Number(event.target.value) })}
              >
                <option value="">—</option>
                {[0, 1, 2, 3, 4].map((grade) => (
                  <option key={grade} value={grade}>
                    {grade}
                  </option>
                ))}
              </select>
            </label>
            <label className="flex flex-col gap-0.5 text-xs text-slate-500">
              Score
              <select
                className={field}
                disabled={readOnly}
                value={bundle.vitals.scoreType ?? ""}
                onChange={(event) => editVitals({ scoreType: event.target.value === "" ? null : event.target.value, actOrCatScore: event.target.value === "" ? null : bundle.vitals.actOrCatScore })}
              >
                <option value="">—</option>
                <option value="ACT">ACT</option>
                <option value="CAT">CAT</option>
              </select>
            </label>
            <Num
              label="ACT/CAT"
              value={bundle.vitals.actOrCatScore}
              disabled={readOnly || !bundle.vitals.scoreType}
              onChange={(value) => editVitals({ actOrCatScore: value })}
            />
            <div className="!w-full">
              <ScoreCalculators
                disabled={readOnly}
                onMmrc={(grade) => editVitals({ mmrcGrade: grade })}
                onAct={(score) => editVitals({ scoreType: "ACT", actOrCatScore: score })}
                onCat={(score) => editVitals({ scoreType: "CAT", actOrCatScore: score })}
              />
            </div>
            <label className="col-span-2 flex items-end gap-2 pb-1 text-sm text-slate-800">
              <input
                type="checkbox"
                disabled={readOnly}
                checked={bundle.vitals.o2SupportLpm > 0}
                onChange={(event) => editVitals({ o2SupportLpm: event.target.checked ? 2 : 0 })}
              />
              {bundle.vitals.o2SupportLpm > 0 ? "Oxygen" : "Room air"}
            </label>
            {bundle.vitals.o2SupportLpm > 0 ? (
              <Num label="O2 L/min" value={bundle.vitals.o2SupportLpm} disabled={readOnly} onChange={(value) => editVitals({ o2SupportLpm: value ?? 0 })} />
            ) : null}
          </div>
        </section>

        <section id="visit-complaints" className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <div className="mb-2 flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase text-slate-500">Complaints</h2>
            <TemplateSelect type="chief_complaint" templates={templates.data ?? []} disabled={readOnly} onPick={(id) => void useTemplate(id)} />
          </div>
          <div className="mb-2 flex flex-wrap gap-1">
            {["Cough", "Dyspnea", "Wheeze", "Fever", "Chest pain"].map((symptom) => (
              <button key={symptom} type="button" disabled={readOnly} className="rounded-full border border-slate-200 bg-white px-2 py-0.5 text-xs text-slate-700 transition-colors duration-150 hover:bg-teal-50" onClick={() => editVisit((visit) => ({ ...visit, chiefComplaints: [...visit.chiefComplaints, { symptom, duration: "", notes: "" }] }))}>
                {symptom}
              </button>
            ))}
            {["3d", "5d", "1w", "2w", "1m"].map((duration) => (
              <button key={duration} type="button" disabled={readOnly} className="rounded-full border border-slate-200 px-2 py-0.5 text-xs text-slate-500 transition-colors duration-150 hover:bg-slate-50" onClick={() => editVisit((visit) => {
                if (visit.chiefComplaints.length === 0) return visit;
                const next = visit.chiefComplaints.slice();
                const last = next[next.length - 1];
                if (!last) return visit;
                next[next.length - 1] = { ...last, duration };
                return { ...visit, chiefComplaints: next };
              })}>
                {duration}
              </button>
            ))}
          </div>
          {bundle.visit.chiefComplaints.map((complaint, index) => (
            <div key={index} className="mb-1 grid grid-cols-[1fr_8rem_1fr_auto] gap-1">
              <input className={field} disabled={readOnly} value={complaint.symptom} aria-label="Symptom" onChange={(event) => updateComplaint(index, { symptom: event.target.value })} />
              <input className={field} disabled={readOnly} value={complaint.duration} aria-label="Duration" onChange={(event) => updateComplaint(index, { duration: event.target.value })} />
              <input className={field} disabled={readOnly} value={complaint.notes} aria-label="Complaint notes" onChange={(event) => updateComplaint(index, { notes: event.target.value })} />
              <button type="button" disabled={readOnly} className="text-sm text-slate-600" onClick={() => removeAt(index, "complaints")}>
                Remove
              </button>
            </div>
          ))}
          <button
            type="button"
            disabled={readOnly}
            className="text-sm text-teal-800"
            onClick={() => editVisit((visit) => ({ ...visit, chiefComplaints: [...visit.chiefComplaints, { symptom: "", duration: "", notes: "" }] }))}
          >
            Add complaint
          </button>
        </section>

        <section className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <h2 className="mb-1 text-xs font-semibold uppercase text-slate-500">General exam</h2>
          <textarea
            className={field}
            rows={2}
            disabled={readOnly}
            value={bundle.visit.generalExamText}
            onChange={(event) => editVisit((visit) => ({ ...visit, generalExamText: event.target.value }))}
          />
        </section>

        <Collapsible open={lungsOpen} onOpenChange={setLungsOpen}>
        <section
          id="visit-lungs"
          className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs"
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget as Node | null)) {
              void flushPersist();
            }
          }}
        >
          <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
            <CollapsibleTrigger className="text-xs font-semibold uppercase text-slate-500">Lungs</CollapsibleTrigger>
            <Button type="button" size="sm" variant="outline" disabled={readOnly} onClick={() => { setLungsOpen(true); editVisit((visit) => ({ ...visit, respiratoryExam: { airEntry: "equal", RUL: normalZone(), RML: normalZone(), RLL: normalZone(), LUL: normalZone(), Lingular: normalZone(), LLL: normalZone() } })); }}>
              Normal BAE, No added sounds
            </Button>
          </div>
          <CollapsibleContent>
          <label className="mb-2 flex items-center gap-2 text-sm">
            Air entry
            <select
              className={field}
              disabled={readOnly}
              value={bundle.visit.respiratoryExam.airEntry}
              onChange={(event) => patchExam({ airEntry: event.target.value })}
            >
              <option value="equal">Equal</option>
              <option value="reducedRight">Reduced right</option>
              <option value="reducedLeft">Reduced left</option>
              <option value="absent">Absent</option>
            </select>
          </label>
          <div className="grid grid-cols-3 gap-2">
            {ZONES.map((zone) => (
              <ZoneEditor
                key={zone}
                zone={zone}
                finding={bundle.visit.respiratoryExam[zone]}
                disabled={readOnly}
                onChange={(finding) => patchExam({ [zone]: finding })}
              />
            ))}
          </div>
          </CollapsibleContent>
        </section>
        </Collapsible>

        <Collapsible open={spiroOpen || spirometryHasValues(bundle.spirometry)} onOpenChange={setSpiroOpen}>
        <section id="visit-spiro" className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <CollapsibleTrigger className="text-xs font-semibold uppercase text-slate-500">Spirometry</CollapsibleTrigger>
          <CollapsibleContent>
            <div className="mt-2 grid grid-cols-4 gap-2">
              <Num label="Pre FEV1 L" value={bundle.spirometry?.preFev1L ?? null} disabled={readOnly} onChange={(value) => editSpiro({ preFev1L: value })} />
              <Num label="Pre FVC L" value={bundle.spirometry?.preFvcL ?? null} disabled={readOnly} onChange={(value) => editSpiro({ preFvcL: value })} />
              <Num label="FEV1 %pred" value={bundle.spirometry?.preFev1PctPred ?? null} disabled={readOnly} onChange={(value) => editSpiro({ preFev1PctPred: value })} />
              <Num label="FEV1/FVC %" value={bundle.spirometry?.preRatioPct ?? null} disabled={readOnly} onChange={(value) => editSpiro({ preRatioPct: value })} />
              <Num label="Post FEV1 L" value={bundle.spirometry?.postFev1L ?? null} disabled={readOnly} onChange={(value) => editSpiro({ postFev1L: value })} />
              <Num label="Post FVC L" value={bundle.spirometry?.postFvcL ?? null} disabled={readOnly} onChange={(value) => editSpiro({ postFvcL: value })} />
              <label className="flex flex-col gap-0.5 text-xs text-slate-500">
                Reversibility %
                <span className="px-2 py-1 text-sm text-slate-900">
                  {bundle.spirometry?.reversibilityPct === null || bundle.spirometry?.reversibilityPct === undefined
                    ? "—"
                    : bundle.spirometry.reversibilityPct.toFixed(1)}
                </span>
              </label>
              <label className="col-span-4 flex flex-col gap-0.5 text-xs text-slate-500">
                Interpretation
                <input
                  className={field}
                  disabled={readOnly}
                  value={bundle.spirometry?.interpretation ?? ""}
                  onChange={(event) => editSpiro({ interpretation: event.target.value })}
                />
              </label>
            </div>
          </CollapsibleContent>
        </section>
        </Collapsible>

        <section id="visit-rx" className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <div className="mb-2 flex flex-wrap items-center gap-2">
            <h2 className="text-xs font-semibold uppercase text-slate-500">Prescription</h2>
            <button type="button" disabled={readOnly} className="text-sm text-teal-800" onClick={() => void copyRx(false)}>
              Copy last Rx
            </button>
            <Button type="button" size="sm" variant="outline" disabled={readOnly} onClick={() => setGroupSheet(true)}>
              Rx group
            </Button>
          </div>
          {copyMessage ? (
            <p className="mb-2 text-sm text-red-700">
              {copyMessage}{" "}
              {copyMessage === "This visit already has a prescription" ? (
                <button type="button" className="text-teal-800" onClick={() => void copyRx(true)}>
                  Replace
                </button>
              ) : null}
            </p>
          ) : null}
          <Autocomplete
            query={rxQuery}
            onQueryChange={setRxQuery}
            items={matches}
            itemKey={(drug) => drug.id}
            placeholder="Brand or salt"
            ariaLabel="Drug search"
            onSelect={(drug) => addDrug(drug)}
            renderItem={(drug) => (
              <span>
                {drug.brandName} · {drug.genericSalt} · {drug.formulation} {drug.strength} · {drug.defaultDosage}
              </span>
            )}
          />
          <ul className="mt-2 space-y-2">
            {bundle.items.map((item, index) => (
              <li key={item.id} className="rounded border border-slate-200 p-2">
                <div className="mb-1 flex items-center justify-between gap-2 text-sm">
                  <span>
                    {item.brandName} {item.strength} {item.formulation}
                    <span className="text-slate-500"> · {item.genericSalt}</span>
                  </span>
                  <span className="flex gap-2">
                    <button type="button" disabled={readOnly} onClick={() => moveItem(index, -1)}>
                      Up
                    </button>
                    <button type="button" disabled={readOnly} onClick={() => moveItem(index, 1)}>
                      Down
                    </button>
                    <button type="button" disabled={readOnly} onClick={() => removeItem(item.id)}>
                      Remove
                    </button>
                  </span>
                </div>
                <div className="grid grid-cols-4 gap-1">
                  <input
                    id={`dose-${item.id}`}
                    className={field}
                    disabled={readOnly}
                    data-dose-field="1"
                    data-item-id={item.id}
                    aria-label="Dose"
                    value={item.dosagePattern}
                    onChange={(event) => patchItem(item.id, { dosagePattern: event.target.value })}
                  />
                  <input className={field} disabled={readOnly} aria-label="Timing" value={item.timing} onChange={(event) => patchItem(item.id, { timing: event.target.value })} />
                  <div className="col-span-4 flex flex-wrap gap-1">
                    {["1-0-0", "0-0-1", "1-0-1", "1-1-1", "BD", "TDS", "SOS", "HS"].map((dose) => (
                      <button key={dose} type="button" disabled={readOnly} className="rounded-full border border-slate-200 px-2 py-0.5 text-xs transition-colors duration-150 hover:bg-teal-50" onClick={() => patchItem(item.id, { dosagePattern: dose })}>{dose}</button>
                    ))}
                    {["AC", "PC", "HS"].map((timing) => (
                      <button key={timing} type="button" disabled={readOnly} className="rounded-full border border-slate-200 px-2 py-0.5 text-xs text-slate-500 transition-colors duration-150 hover:bg-slate-50" onClick={() => patchItem(item.id, { timing })}>{timing}</button>
                    ))}
                    {[3, 5, 7, 14].map((days) => (
                      <button key={days} type="button" disabled={readOnly} className="rounded-full border border-slate-200 px-2 py-0.5 text-xs text-slate-500 transition-colors duration-150 hover:bg-slate-50" onClick={() => patchItem(item.id, { durationDays: days })}>{days}d</button>
                    ))}
                  </div>
                  <input
                    className={field}
                    disabled={readOnly}
                    aria-label="Duration days"
                    value={item.durationDays ?? ""}
                    onChange={(event) => {
                      const parsed = parseNumber(event.target.value);
                      if (parsed !== undefined) {
                        patchItem(item.id, { durationDays: parsed === null ? null : Math.trunc(parsed) });
                      }
                    }}
                  />
                  {item.deviceInstruction || noteRows.includes(item.id) ? (
                    <input
                      className={`${field} col-span-4`}
                      disabled={readOnly}
                      aria-label="Device instruction"
                      value={item.deviceInstruction}
                      onChange={(event) => patchItem(item.id, { deviceInstruction: event.target.value })}
                    />
                  ) : (
                    <button type="button" disabled={readOnly} className="col-span-4 w-fit text-xs text-teal-800" onClick={() => setNoteRows((rows) => [...rows, item.id])}>
                      + Note
                    </button>
                  )}
                </div>
                <button
                  type="button"
                  disabled={readOnly}
                  className="mt-1 text-sm text-teal-800"
                  onClick={() =>
                    patchItem(item.id, item.taperSteps.length > 0
                      ? { taperSteps: [], isTapered: false }
                      : {
                          taperSteps: [{ stepOrder: 1, doseText: item.dosagePattern || "1-0-0", durationDays: 5 }],
                          isTapered: true,
                        })
                  }
                >
                  {item.taperSteps.length > 0 ? "Clear taper" : "+ Taper"}
                </button>
                {item.taperSteps.map((step, stepIndex) => (
                  <div key={`${item.id}-${stepIndex}`} className="mt-1 grid grid-cols-[1fr_8rem_auto] gap-1">
                    <input
                      className={field}
                      disabled={readOnly}
                      aria-label="Taper dose"
                      value={step.doseText}
                      onChange={(event) => replaceStep(item, stepIndex, { ...step, doseText: event.target.value })}
                    />
                    <input
                      className={field}
                      disabled={readOnly}
                      aria-label="Taper days"
                      value={step.durationDays}
                      onChange={(event) => {
                        const parsed = parseNumber(event.target.value);
                        if (parsed !== undefined && parsed !== null) {
                          replaceStep(item, stepIndex, { ...step, durationDays: Math.trunc(parsed) });
                        }
                      }}
                    />
                    <button type="button" disabled={readOnly} onClick={() => removeStep(item, stepIndex)}>
                      Remove step
                    </button>
                  </div>
                ))}
                {item.taperSteps.length > 0 ? (
                  <button
                    type="button"
                    disabled={readOnly}
                    className="mt-1 text-sm text-teal-800"
                    onClick={() =>
                      replaceSteps(item, [...item.taperSteps, { stepOrder: item.taperSteps.length + 1, doseText: "1-0-0", durationDays: 5 }])
                    }
                  >
                    Add step
                  </button>
                ) : null}
              </li>
            ))}
          </ul>
        </section>

        <section className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <div className="mb-1 flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase text-slate-500">Diagnoses</h2>
            <TemplateSelect type="diagnosis" templates={templates.data ?? []} disabled={readOnly} onPick={(id) => void useTemplate(id)} />
          </div>
          <div className="mb-2 flex flex-wrap gap-1">
            {["Asthma", "COPD", "URTI", "Allergic rhinitis", "Acute bronchitis"].map((label) => (
              <button key={label} type="button" disabled={readOnly} className="rounded-full border border-slate-200 px-2 py-0.5 text-xs transition-colors duration-150 hover:bg-teal-50" onClick={() => editVisit((visit) => ({ ...visit, diagnoses: [...visit.diagnoses, { label, icd10Code: null, isPrimary: visit.diagnoses.length === 0 }] }))}>
                {label}
              </button>
            ))}
          </div>
          {bundle.visit.diagnoses.map((diagnosis, index) => (
            <div key={index} className="mb-1 grid grid-cols-[auto_1fr_8rem_auto] gap-1">
              <label className="flex items-center gap-1 text-xs text-slate-600">
                <input type="radio" disabled={readOnly} checked={diagnosis.isPrimary} onChange={() => setPrimary(index)} />
                Primary
              </label>
              <input className={field} disabled={readOnly} value={diagnosis.label} aria-label="Diagnosis" onChange={(event) => updateDiagnosis(index, { label: event.target.value })} />
              <input
                className={field}
                disabled={readOnly}
                value={diagnosis.icd10Code ?? ""}
                aria-label="ICD"
                onChange={(event) => updateDiagnosis(index, { icd10Code: event.target.value || null })}
              />
              <button type="button" disabled={readOnly} onClick={() => removeAt(index, "diagnoses")}>
                Remove
              </button>
            </div>
          ))}
          <button
            type="button"
            disabled={readOnly}
            className="text-sm text-teal-800"
            onClick={() =>
              editVisit((visit) => ({
                ...visit,
                diagnoses: [...visit.diagnoses, { label: "", icd10Code: null, isPrimary: visit.diagnoses.length === 0 }],
              }))
            }
          >
            Add diagnosis
          </button>
        </section>

        <section id="visit-advice" className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <div className="mb-1 flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase text-slate-500">Advice and follow-up</h2>
            <TemplateSelect type="advice" templates={templates.data ?? []} disabled={readOnly} onPick={(id) => void useTemplate(id)} />
          </div>
          <textarea
            className={field}
            rows={3}
            disabled={readOnly}
            value={bundle.visit.adviceText}
            onChange={(event) => editVisit((visit) => ({ ...visit, adviceText: event.target.value }))}
          />
          <div className="mt-2 grid grid-cols-2 gap-2">
            <label className="text-xs text-slate-500">
              Follow-up date
              <input
                type="date"
                className={field}
                disabled={readOnly}
                value={bundle.visit.followUpDate ?? ""}
                onChange={(event) => editVisit((visit) => ({ ...visit, followUpDate: event.target.value || null }))}
              />
            </label>
            <label className="text-xs text-slate-500">
              Follow-up notes
              <input
                className={field}
                disabled={readOnly}
                value={bundle.visit.followUpNotes}
                onChange={(event) => editVisit((visit) => ({ ...visit, followUpNotes: event.target.value }))}
              />
            </label>
          </div>
        </section>

        <section className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
          <div className="mb-1 flex items-center justify-between">
            <h2 className="text-xs font-semibold uppercase text-slate-500">Labs</h2>
            <TemplateSelect type="lab_panel" templates={templates.data ?? []} disabled={readOnly} onPick={(id) => void useTemplate(id)} />
          </div>
          {bundle.visit.labOrders.map((lab, index) => (
            <div key={index} className="mb-1 grid grid-cols-[1fr_1fr_auto] gap-1">
              <input className={field} disabled={readOnly} value={lab.testName} aria-label="Lab test" onChange={(event) => updateLab(index, { testName: event.target.value })} />
              <input className={field} disabled={readOnly} value={lab.notes} aria-label="Lab notes" onChange={(event) => updateLab(index, { notes: event.target.value })} />
              <button type="button" disabled={readOnly} onClick={() => removeAt(index, "labs")}>
                Remove
              </button>
            </div>
          ))}
          <button
            type="button"
            disabled={readOnly}
            className="text-sm text-teal-800"
            onClick={() => editVisit((visit) => ({ ...visit, labOrders: [...visit.labOrders, { testName: "", notes: "" }] }))}
          >
          Add lab
        </button>
        </section>
        {bundle.visit.status === "finalized" ? (
          <section className="mb-3 rounded-xl border border-slate-200/90 bg-white p-4 shadow-xs">
            <h2 className="mb-1 text-xs font-semibold uppercase text-slate-500">Addenda</h2>
            <ul className="mb-2 space-y-1 text-sm">
              {(addenda.data ?? []).map((note) => (
                <li key={note.id}>
                  <span className="text-slate-500">{note.createdAt.replace("T", " ").replace("Z", "")}</span> {note.note}
                </li>
              ))}
            </ul>
            <textarea className={field} rows={2} value={addendum} onChange={(event) => setAddendum(event.target.value)} />
            <button type="button" onClick={() => void saveAddendum()} className="mt-1 text-sm text-teal-800">
              Add addendum
            </button>
          </section>
        ) : null}
      </div>
      <Sheet open={groupSheet} onOpenChange={setGroupSheet}>
        <SheetContent className="overflow-auto">
          <SheetHeader>
            <SheetTitle>Rx groups</SheetTitle>
          </SheetHeader>
          <ul className="space-y-1 p-3">
            {(groups.data ?? []).map((group) => (
              <li key={group.id}>
                <button type="button" className="w-full rounded px-2 py-1 text-left text-sm transition-colors duration-150 hover:bg-teal-50" onClick={() => { setGroupSheet(false); void useGroup(group.id); }}>
                  {group.name}
                </button>
              </li>
            ))}
          </ul>
        </SheetContent>
      </Sheet>
      <Sheet open={addendaOpen} onOpenChange={setAddendaOpen}>
        <SheetContent className="overflow-auto">
          <SheetHeader>
            <SheetTitle>Addenda</SheetTitle>
          </SheetHeader>
          <div className="space-y-2 p-3">
            <ul className="space-y-1 text-sm">
              {(addenda.data ?? []).map((note) => (
                <li key={note.id}>
                  <span className="text-slate-500">{note.createdAt.replace("T", " ").replace("Z", "")}</span> {note.note}
                </li>
              ))}
            </ul>
            <textarea className={field} rows={3} value={addendum} onChange={(event) => setAddendum(event.target.value)} />
            <Button type="button" size="sm" onClick={() => void saveAddendum()}>Add addendum</Button>
          </div>
        </SheetContent>
      </Sheet>
      {preview ? (
        <PrintPreview pdfBase64={preview} printing={printing} onClose={() => setPreview(null)} onPrint={() => void printCurrent()} />
      ) : null}
    </div>
  );
}

function addDrug(drug: FormularyDrug) {
  const id = crypto.randomUUID();
  editBundle((bundle) => ({
    ...bundle,
    items: [
      ...bundle.items,
      {
        id,
        formularyId: drug.id,
        brandName: drug.brandName,
        genericSalt: drug.genericSalt,
        formulation: drug.formulation,
        strength: drug.strength,
        isTapered: false,
        dosagePattern: drug.defaultDosage,
        timing: drug.defaultTiming,
        deviceInstruction: drug.defaultDeviceInstruction,
        durationDays: drug.defaultDurationDays,
        sortOrder: bundle.items.length,
        taperSteps: [],
      },
    ],
  }));
  requestAnimationFrame(() => document.getElementById(`dose-${id}`)?.focus());
}

function patchItem(id: string, patch: Partial<PrescriptionItem>) {
  editBundle((bundle) => ({
    ...bundle,
    items: bundle.items.map((item) => (item.id === id ? { ...item, ...patch } : item)),
  }));
}

function removeItem(id: string) {
  editBundle((bundle) => ({ ...bundle, items: bundle.items.filter((item) => item.id !== id) }));
}

function moveItem(index: number, direction: -1 | 1) {
  editBundle((bundle) => {
    const next = bundle.items.slice();
    const target = index + direction;
    const row = next[index];
    if (!row || target < 0 || target >= next.length) {
      return bundle;
    }
    next.splice(index, 1);
    next.splice(target, 0, row);
    return { ...bundle, items: next.map((item, sortOrder) => ({ ...item, sortOrder })) };
  });
}

function replaceSteps(item: PrescriptionItem, taperSteps: TaperStep[]) {
  patchItem(item.id, { taperSteps, isTapered: taperSteps.length > 0 });
}

function replaceStep(item: PrescriptionItem, index: number, step: TaperStep) {
  replaceSteps(
    item,
    item.taperSteps.map((current, stepIndex) => (stepIndex === index ? step : current)),
  );
}

function removeStep(item: PrescriptionItem, index: number) {
  replaceSteps(
    item,
    item.taperSteps.filter((_, stepIndex) => stepIndex !== index),
  );
}

function updateComplaint(index: number, patch: Partial<Visit["chiefComplaints"][number]>) {
  editVisit((visit) => ({
    ...visit,
    chiefComplaints: visit.chiefComplaints.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)),
  }));
}

function updateDiagnosis(index: number, patch: Partial<Visit["diagnoses"][number]>) {
  editVisit((visit) => ({
    ...visit,
    diagnoses: visit.diagnoses.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)),
  }));
}

function updateLab(index: number, patch: Partial<Visit["labOrders"][number]>) {
  editVisit((visit) => ({
    ...visit,
    labOrders: visit.labOrders.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)),
  }));
}

function removeAt(index: number, kind: "complaints" | "diagnoses" | "labs") {
  editVisit((visit) => {
    if (kind === "complaints") {
      return { ...visit, chiefComplaints: visit.chiefComplaints.filter((_, rowIndex) => rowIndex !== index) };
    }
    if (kind === "diagnoses") {
      return { ...visit, diagnoses: visit.diagnoses.filter((_, rowIndex) => rowIndex !== index) };
    }
    return { ...visit, labOrders: visit.labOrders.filter((_, rowIndex) => rowIndex !== index) };
  });
}

function setPrimary(index: number) {
  editVisit((visit) => ({
    ...visit,
    diagnoses: visit.diagnoses.map((row, rowIndex) => ({ ...row, isPrimary: rowIndex === index })),
  }));
}

function patchExam(patch: Partial<RespiratoryExam>) {
  editVisit((visit) => ({ ...visit, respiratoryExam: { ...visit.respiratoryExam, ...patch } }));
}

function normalZone(): ZoneFinding {
  return { breathSounds: "vesicular", added: "none", note: "" };
}

function spirometryHasValues(row: Spirometry | null): boolean {
  if (!row) {
    return false;
  }
  return [row.preFev1L, row.preFvcL, row.preFev1PctPred, row.preRatioPct, row.postFev1L, row.postFvcL].some((value) => value !== null) || row.interpretation.trim() !== "";
}

function Num({
  label,
  value,
  onChange,
  disabled,
  warn = false,
}: {
  label: string;
  value: number | null;
  onChange: (value: number | null) => void;
  disabled: boolean;
  warn?: boolean;
}) {
  return (
    <label className={`flex flex-col gap-0.5 text-xs ${warn ? "text-rose-600" : "text-slate-500"}`}>
      {label}
      <input
        className={`${field} ${warn ? "border-rose-600 text-rose-600" : ""}`}
        disabled={disabled}
        inputMode="decimal"
        value={value ?? ""}
        onChange={(event) => {
          const parsed = parseNumber(event.target.value);
          if (parsed !== undefined) {
            onChange(parsed);
          }
        }}
      />
    </label>
  );
}

function ZoneEditor({
  zone,
  finding,
  disabled,
  onChange,
}: {
  zone: ZoneKey;
  finding: ZoneFinding;
  disabled: boolean;
  onChange: (finding: ZoneFinding) => void;
}) {
  return (
    <div className="rounded border border-slate-100 p-1">
      <p className="text-xs font-semibold text-slate-700">{zone}</p>
      <select className={field} disabled={disabled} value={finding.breathSounds} aria-label={`${zone} breath sounds`} onChange={(event) => onChange({ ...finding, breathSounds: event.target.value })}>
        <option value="vesicular">Vesicular</option>
        <option value="bronchial">Bronchial</option>
        <option value="diminished">Diminished</option>
        <option value="absent">Absent</option>
      </select>
      <select className={`${field} mt-1`} disabled={disabled} value={finding.added} aria-label={`${zone} added sounds`} onChange={(event) => onChange({ ...finding, added: event.target.value })}>
        <option value="none">None</option>
        <option value="wheeze">Wheeze</option>
        <option value="crackles">Crackles</option>
        <option value="rhonchi">Rhonchi</option>
        <option value="pleuralRub">Pleural rub</option>
      </select>
      <input className={`${field} mt-1`} disabled={disabled} value={finding.note} aria-label={`${zone} note`} onChange={(event) => onChange({ ...finding, note: event.target.value })} />
    </div>
  );
}

function TemplateSelect({
  type,
  templates,
  disabled,
  onPick,
}: {
  type: "chief_complaint" | "diagnosis" | "advice" | "lab_panel";
  templates: Array<{ id: string; templateType: string; title: string }>;
  disabled: boolean;
  onPick: (id: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const matches = templates.filter((template) => template.templateType === type);
  return (
    <>
      <Button type="button" size="sm" variant="outline" disabled={disabled} onClick={() => setOpen(true)}>
        Template
      </Button>
      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent className="overflow-auto">
          <SheetHeader>
            <SheetTitle>Templates</SheetTitle>
          </SheetHeader>
          <ul className="space-y-1 p-3">
            {matches.map((template) => (
              <li key={template.id}>
                <button type="button" className="w-full rounded px-2 py-1 text-left text-sm transition-colors duration-150 hover:bg-teal-50" onClick={() => { setOpen(false); onPick(template.id); }}>
                  {template.title}
                </button>
              </li>
            ))}
          </ul>
        </SheetContent>
      </Sheet>
    </>
  );
}

function isBlankVisit(bundle: VisitBundle): boolean {
  const hasComplaint = bundle.visit.chiefComplaints.some((item) => item.symptom.trim() !== "");
  const hasDiagnosis = bundle.visit.diagnoses.some((item) => item.label.trim() !== "");
  return !hasComplaint && !hasDiagnosis && bundle.items.length === 0;
}
