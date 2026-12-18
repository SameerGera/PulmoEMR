import { useQuery } from "@tanstack/react-query";
import { openPath } from "@tauri-apps/plugin-opener";
import { useEffect, useState } from "react";
import { startDraftVisit } from "../visit/startVisit";
import { PrintPreview } from "../visit/PrintPreview";
import { TrendPanel } from "../trends/TrendPanel";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  ageLabel,
  asIpcError,
  createVisit,
  getPatient,
  getVisit,
  listVisits,
  printVisitPdf,
  renderVisitPdf,
  saveVisitDraft,
  type Vitals,
} from "../../lib/ipc";
import { isNewVisitChord } from "../../lib/shortcuts";
import { useShell } from "../../stores/shell";

export function PatientChart() {
  const patientId = useShell((state) => state.patientId);
  const openEdit = useShell((state) => state.openEdit);
  const showVisit = useShell((state) => state.showVisit);
  const showRegistry = useShell((state) => state.showRegistry);
  const [visitError, setVisitError] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);
  const [preview, setPreview] = useState<string | null>(null);
  const [printing, setPrinting] = useState(false);
  const [previewVisitId, setPreviewVisitId] = useState<string | null>(null);
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      const shell = useShell.getState();
      if (shell.view !== "patient" || shell.paletteOpen || shell.formMode || !patientId) {
        return;
      }
      if (!isNewVisitChord(event)) {
        return;
      }
      event.preventDefault();
      void begin();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [patientId]);

  async function begin() {
    if (!patientId || starting) {
      return;
    }
    setStarting(true);
    try {
      await startDraftVisit(patientId);
      setVisitError(null);
    } catch (error) {
      setVisitError(asIpcError(error).message);
    } finally {
      setStarting(false);
    }
  }

  async function copyRx(sourceVisitId: string) {
    if (!patientId || starting) {
      return;
    }
    setStarting(true);
    try {
      const visit = await createVisit(patientId);
      const created = await getVisit(visit.id);
      const source = await getVisit(sourceVisitId);
      await saveVisitDraft({
        id: created.visit.id,
        chiefComplaints: created.visit.chiefComplaints,
        generalExamText: created.visit.generalExamText,
        respiratoryExam: created.visit.respiratoryExam,
        diagnoses: created.visit.diagnoses,
        labOrders: created.visit.labOrders,
        adviceText: created.visit.adviceText,
        followUpDate: created.visit.followUpDate,
        followUpNotes: created.visit.followUpNotes,
        vitals: created.vitals,
        spirometry: created.spirometry,
        items: source.items.map((item) => ({ ...item, id: crypto.randomUUID() })),
      });
      showVisit(patientId, visit.id);
      setVisitError(null);
    } catch (error) {
      setVisitError(asIpcError(error).message);
    } finally {
      setStarting(false);
    }
  }

  async function openPreview(visitId: string) {
    try {
      const file = await renderVisitPdf(visitId);
      setPreviewVisitId(visitId);
      setPreview(file.pdfBase64);
      setVisitError(null);
    } catch (error) {
      setVisitError(asIpcError(error).message);
    }
  }

  async function printCurrent() {
    if (!previewVisitId) {
      return;
    }
    setPrinting(true);
    try {
      const file = await printVisitPdf(previewVisitId);
      await openPath(file.path);
    } catch (error) {
      setVisitError(asIpcError(error).message);
    } finally {
      setPrinting(false);
    }
  }

  const patient = useQuery({
    queryKey: ["patient", patientId],
    queryFn: () => getPatient(patientId ?? ""),
    enabled: Boolean(patientId),
  });
  const history = useQuery({
    queryKey: ["visits", patientId, "history"],
    queryFn: async () => {
      const rows = await listVisits(patientId ?? "");
      return Promise.all(rows.map((row) => getVisit(row.id)));
    },
    enabled: Boolean(patientId),
  });

  if (!patientId) {
    return <p className="p-4 text-sm text-slate-500">No patient selected</p>;
  }
  if (patient.isLoading) {
    return <p className="p-4 text-sm text-slate-500">Loading</p>;
  }
  if (patient.error || !patient.data) {
    return <p className="p-4 text-sm text-red-700">{asIpcError(patient.error).message}</p>;
  }

  const row = patient.data;
  const ageSex = `${row.ageYears === null || (row.ageYears === 0 && !row.dob) ? "—" : ageLabel(row.ageYears, row.dob)} / ${row.sex}`;
  const visits = history.data ?? [];

  return (
    <section className="min-h-0 flex-1 overflow-auto p-4">
      <Button type="button" size="sm" variant="ghost" className="mb-2" onClick={showRegistry}>
        ← Registry
      </Button>
      <Card>
        <CardContent className="flex flex-wrap items-start justify-between gap-3 pt-3">
          <div className="min-w-0">
            <h1 className="text-base font-semibold text-slate-900">{row.fullName}</h1>
            <p className="mt-1 text-sm text-slate-600">
              {ageSex} · {row.uhid} · {row.phone ?? "No phone"}
            </p>
            {row.allergiesText.trim() ? (
              <div className="mt-2 flex flex-wrap gap-1">
                {row.allergiesText.split(/[,;]/).map((item) => item.trim()).filter(Boolean).map((item) => (
                  <Badge key={item} variant="allergy">{item}</Badge>
                ))}
              </div>
            ) : (
              <p className="mt-2 text-xs text-slate-500">Allergies: none recorded</p>
            )}
          </div>
          <div className="flex gap-2">
            <Button type="button" size="sm" disabled={starting} onClick={() => void begin()}>
              + New Visit
            </Button>
            <Button type="button" size="sm" variant="outline" onClick={openEdit}>
              Edit Patient
            </Button>
          </div>
        </CardContent>
      </Card>
      {visitError ? <p className="mt-2 text-sm text-red-700">{visitError}</p> : null}
      {history.error ? <p className="mt-2 text-sm text-red-700">{asIpcError(history.error).message}</p> : null}
      <h2 className="mt-4 text-sm font-semibold text-slate-900">Medication & Visit History</h2>
      <div className="mt-2 space-y-2">
        {visits.map((bundle) => {
          const open = !collapsed[bundle.visit.id];
          const stamp = formatVisitStamp(bundle.visit.finalizedAt ?? bundle.visit.createdAt);
          const vitals = vitalsSummary(bundle.vitals);
          return (
            <Card key={bundle.visit.id}>
              <CardContent className="pt-3">
                <div className="flex flex-wrap items-center gap-2">
                  <button
                    type="button"
                    className="text-left text-sm font-semibold text-slate-900"
                    onClick={() => setCollapsed((current) => ({ ...current, [bundle.visit.id]: open }))}
                  >
                    {stamp}
                  </button>
                  <Badge variant={bundle.visit.status === "finalized" ? "default" : "warning"}>
                    {bundle.visit.status === "finalized" ? "Finalized" : "Draft"}
                  </Badge>
                </div>
                {open ? (
                  <div className="mt-2 space-y-2 text-sm">
                    {bundle.visit.chiefComplaints.length > 0 ? (
                      <p>
                        <span className="font-medium text-slate-700">Complaints: </span>
                        {bundle.visit.chiefComplaints.map((item) => item.symptom).filter(Boolean).join(", ")}
                      </p>
                    ) : null}
                    {vitals ? <p className="text-slate-700">{vitals}</p> : null}
                    {bundle.visit.diagnoses.length > 0 ? (
                      <div className="flex flex-wrap gap-1">
                        {bundle.visit.diagnoses.map((diagnosis) => (
                          <Badge key={`${diagnosis.label}-${diagnosis.icd10Code ?? ""}`} variant={diagnosis.isPrimary ? "default" : "outline"}>
                            {diagnosis.label}
                          </Badge>
                        ))}
                      </div>
                    ) : null}
                    {bundle.items.length > 0 ? (
                      <div className="overflow-auto rounded-md border border-slate-200">
                        <table className="w-full text-left text-xs">
                          <thead className="bg-slate-50 text-slate-500">
                            <tr>
                              <th className="px-2 py-1 font-medium">Medicine</th>
                              <th className="px-2 py-1 font-medium">Dose</th>
                              <th className="px-2 py-1 font-medium">Timing</th>
                              <th className="px-2 py-1 font-medium">Duration</th>
                            </tr>
                          </thead>
                          <tbody>
                            {bundle.items.map((item) => (
                              <tr key={item.id} className="border-t border-slate-100 align-top">
                                <td className="px-2 py-1.5">
                                  <div className="font-medium text-slate-900">
                                    {item.formulation} {item.brandName} {item.strength}
                                  </div>
                                  <div className="uppercase text-slate-500">{item.genericSalt}</div>
                                  {item.deviceInstruction ? <div className="text-slate-500">{item.deviceInstruction}</div> : null}
                                  {item.taperSteps.map((step) => (
                                    <div key={`${item.id}-${step.stepOrder}`} className="pl-3 text-slate-700">
                                      • {step.doseText} × {step.durationDays} days
                                    </div>
                                  ))}
                                </td>
                                <td className="px-2 py-1.5">{item.dosagePattern || "—"}</td>
                                <td className="px-2 py-1.5">{item.timing || "—"}</td>
                                <td className="px-2 py-1.5">{item.durationDays === null ? "—" : `${item.durationDays} days`}</td>
                              </tr>
                            ))}
                          </tbody>
                        </table>
                      </div>
                    ) : (
                      <p className="text-slate-500">No medicines recorded</p>
                    )}
                    {bundle.visit.adviceText.trim() ? (
                      <p><span className="font-medium text-slate-700">Advice: </span>{bundle.visit.adviceText}</p>
                    ) : null}
                    {bundle.visit.followUpDate ? (
                      <p><span className="font-medium text-slate-700">Follow-up: </span>{formatDateOnly(bundle.visit.followUpDate)}</p>
                    ) : null}
                    <div className="flex flex-wrap gap-2 pt-1">
                      {bundle.visit.status === "draft" ? (
                        <Button type="button" size="sm" onClick={() => showVisit(patientId, bundle.visit.id)}>
                          Open / Edit
                        </Button>
                      ) : (
                        <>
                          <Button type="button" size="sm" variant="outline" onClick={() => showVisit(patientId, bundle.visit.id)}>
                            View Visit
                          </Button>
                          <Button type="button" size="sm" variant="outline" onClick={() => void openPreview(bundle.visit.id)}>
                            Preview / Print PDF
                          </Button>
                        </>
                      )}
                      {bundle.items.length > 0 ? (
                        <Button type="button" size="sm" variant="outline" disabled={starting} onClick={() => void copyRx(bundle.visit.id)}>
                          Start New Visit (Copy This Rx)
                        </Button>
                      ) : null}
                    </div>
                  </div>
                ) : null}
              </CardContent>
            </Card>
          );
        })}
        {visits.length === 0 && !history.isFetching ? <p className="text-sm text-slate-500">No visits yet</p> : null}
      </div>
      <div className="mt-6">
        <TrendPanel patientId={patientId} />
      </div>
      {preview ? (
        <PrintPreview pdfBase64={preview} printing={printing} onClose={() => setPreview(null)} onPrint={() => void printCurrent()} />
      ) : null}
    </section>
  );
}

function formatVisitStamp(value: string): string {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }
  const day = date.toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" });
  const time = date.toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit", hour12: true });
  return `${day} · ${time}`;
}

function formatDateOnly(value: string): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(value);
  if (!match) {
    return value;
  }
  const date = new Date(Number(match[1]), Number(match[2]) - 1, Number(match[3]));
  return date.toLocaleDateString("en-GB", { day: "2-digit", month: "short", year: "numeric" });
}

function vitalsSummary(vitals: Vitals): string {
  const parts: string[] = [];
  if (vitals.bpSystolic !== null && vitals.bpDiastolic !== null) {
    parts.push(`BP: ${vitals.bpSystolic}/${vitals.bpDiastolic} mmHg`);
  }
  if (vitals.spo2Pct !== null) {
    parts.push(`SpO2: ${vitals.spo2Pct}%`);
  }
  if (vitals.o2SupportLpm > 0) {
    parts.push(`O2: ${vitals.o2SupportLpm} L/min`);
  }
  if (vitals.respRate !== null) {
    parts.push(`RR: ${vitals.respRate} /min`);
  }
  if (vitals.pulseBpm !== null) {
    parts.push(`HR: ${vitals.pulseBpm} /min`);
  }
  if (vitals.tempF !== null) {
    parts.push(`Temp: ${vitals.tempF}°F`);
  }
  if (vitals.weightKg !== null) {
    parts.push(`Wt: ${vitals.weightKg} kg`);
  }
  return parts.join("  |  ");
}
