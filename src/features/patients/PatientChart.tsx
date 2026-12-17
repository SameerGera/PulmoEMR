import { useQuery } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { startDraftVisit } from "../visit/startVisit";
import { TrendPanel } from "../trends/TrendPanel";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { ageLabel, asIpcError, getPatient, type SmokingStatus } from "../../lib/ipc";
import { isNewVisitChord } from "../../lib/shortcuts";
import { useShell } from "../../stores/shell";

const SMOKING: Record<SmokingStatus, string> = {
  never: "Never",
  former: "Former",
  current: "Current",
  unknown: "Unknown",
};

export function PatientChart() {
  const patientId = useShell((state) => state.patientId);
  const openEdit = useShell((state) => state.openEdit);
  const [visitError, setVisitError] = useState<string | null>(null);
  const [starting, setStarting] = useState(false);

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
  const patient = useQuery({
    queryKey: ["patient", patientId],
    queryFn: () => getPatient(patientId ?? ""),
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
  const fields: Array<[string, string]> = [
    ["UHID", row.uhid],
    ["Name", row.fullName],
    ["Phone", row.phone ?? "—"],
    ["Sex", row.sex],
    ["DOB", row.dob ?? "—"],
    ["Age", row.ageYears === null || (row.ageYears === 0 && !row.dob) ? "—" : ageLabel(row.ageYears, row.dob)],
    ["Address", row.address ?? "—"],
    ["Allergies", row.allergiesText || "—"],
    ["Chronic conditions", row.chronicConditionsText || "—"],
    ["Smoking", SMOKING[row.smokingStatus]],
    ["Pack-years", row.smokingStatus === "never" || row.smokingPackYears === null ? "—" : String(row.smokingPackYears)],
  ];

  return (
    <section className="min-h-0 flex-1 overflow-auto p-4">
        <div className="mb-3 flex flex-wrap items-center gap-3">
        <h1 className="text-base font-semibold text-slate-900">{row.fullName}</h1>
        <div className="flex gap-2">
          <Button type="button" size="sm" disabled={starting} onClick={() => void begin()}>
            New visit
          </Button>
          <Button type="button" size="sm" variant="outline" onClick={openEdit}>
            Edit
          </Button>
        </div>
      </div>
      {visitError ? <p className="mb-2 text-sm text-red-700">{visitError}</p> : null}
      {row.allergiesText.trim() ? (
        <div className="mb-3 flex flex-wrap gap-1">
          {row.allergiesText.split(/[,;]/).map((item) => item.trim()).filter(Boolean).map((item) => (
            <Badge key={item} variant="allergy">{item}</Badge>
          ))}
        </div>
      ) : null}
      <Card className="max-w-3xl">
      <CardContent className="pt-3">
      <dl className="grid grid-cols-[10rem_1fr] gap-x-3 gap-y-1 text-sm">
        {fields.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-slate-500">{label}</dt>
            <dd className="break-words text-slate-900">{value}</dd>
          </div>
        ))}
      </dl>
      </CardContent>
      </Card>
      <div className="mt-6 max-w-3xl">
        <TrendPanel patientId={patientId} />
      </div>
    </section>
  );
}
