import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ageLabel, asIpcError, getPatient, getPatientTrends, searchPatients, type TrendPoint } from "../../lib/ipc";
import { useShell } from "../../stores/shell";

const TEAL = "#0f766e";
const SLATE = "#334155";

export function TrendPanel({ patientId }: { patientId: string | null }) {
  const selectPatient = useShell((state) => state.selectPatient);
  const clearPatient = useShell((state) => state.clearPatient);
  const standalone = useShell((state) => state.view === "trends");
  const [query, setQuery] = useState("");
  const patients = useQuery({
    queryKey: ["patients", "trends-picker", query],
    queryFn: () => searchPatients(query, query.trim() === "" ? 12 : 20),
    enabled: standalone && !patientId,
  });
  const patient = useQuery({
    queryKey: ["patient", patientId],
    queryFn: () => getPatient(patientId ?? ""),
    enabled: standalone && Boolean(patientId),
  });
  const trends = useQuery({
    queryKey: ["trends", patientId],
    queryFn: () => getPatientTrends(patientId ?? ""),
    enabled: Boolean(patientId),
  });

  if (standalone && !patientId) {
    return (
      <div className="flex min-h-full items-center justify-center">
        <Card className="w-full max-w-lg p-4">
          <CardHeader className="px-0 pt-0">
            <CardTitle>Select a patient</CardTitle>
          </CardHeader>
          <CardContent className="space-y-2 px-0 pb-0">
            <Input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Name, phone, or UHID" aria-label="Search patients" autoFocus />
            <ul className="max-h-72 divide-y divide-slate-100 overflow-auto">
              {(patients.data ?? []).map((row) => (
                <li key={row.id}>
                  <button type="button" className="flex w-full items-center justify-between px-1 py-2 text-left text-sm transition-colors duration-150 hover:bg-slate-50" onClick={() => selectPatient(row.id)}>
                    <span className="font-medium text-slate-900">{row.fullName}</span>
                    <span className="text-xs text-slate-500">{row.uhid} · {ageLabel(row.ageYears, row.dob)}</span>
                  </button>
                </li>
              ))}
            </ul>
            {(patients.data ?? []).length === 0 && !patients.isFetching ? <p className="text-sm text-slate-500">No patients</p> : null}
          </CardContent>
        </Card>
      </div>
    );
  }

  if (trends.isLoading) {
    return <p className="text-sm text-slate-500">Loading trends</p>;
  }
  if (trends.error || !trends.data) {
    return <p className="text-sm text-red-700">{asIpcError(trends.error).message}</p>;
  }
  const data = trends.data;
  const empty = data.fev1Pre.length + data.fev1Post.length + data.pefr.length + data.spo2.length + data.systolic.length + data.weight.length === 0;

  return (
    <div className="space-y-3">
      {standalone ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-slate-200/90 bg-white px-3 py-2 shadow-xs">
          <p className="text-sm text-slate-700">{patient.data ? `${patient.data.fullName} · ${patient.data.uhid}` : "Patient"}</p>
          <Button type="button" size="sm" variant="outline" onClick={() => clearPatient()}>Change patient</Button>
        </div>
      ) : null}
    <Card className="space-y-3 p-3">
      <CardHeader className="px-0 py-0">
        <CardTitle className="text-xs font-semibold uppercase text-slate-500">Trends</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3 px-0 pb-0">
      {empty ? <p className="text-sm text-slate-500">No finalized measurements</p> : null}
      <MiniChart title="FEV1 L" series={[{ label: "Pre", points: data.fev1Pre, color: TEAL }, { label: "Post", points: data.fev1Post, color: SLATE }]} />
      <MiniChart title="PEFR" series={[{ label: "PEFR", points: data.pefr, color: TEAL }]} />
      <MiniChart title="SpO2" series={[{ label: "SpO2", points: data.spo2, color: TEAL }]} />
      <MiniChart title="BP" series={[{ label: "Systolic", points: data.systolic, color: TEAL }, { label: "Diastolic", points: data.diastolic, color: SLATE }]} />
      <MiniChart title="Weight kg" series={[{ label: "Weight", points: data.weight, color: TEAL }]} />
      </CardContent>
    </Card>
    </div>
  );
}

function MiniChart({
  title,
  series,
}: {
  title: string;
  series: Array<{ label: string; points: TrendPoint[]; color: string }>;
}) {
  const host = useRef<HTMLDivElement>(null);
  const filled = series.some((item) => item.points.length > 0);

  useEffect(() => {
    const node = host.current;
    if (!node || !filled) {
      return;
    }
    const times = Array.from(new Set(series.flatMap((item) => item.points.map((point) => Date.parse(point.visitDate)))))
      .filter((time) => Number.isFinite(time))
      .sort((left, right) => left - right);
    const lookup = series.map((item) => new Map(item.points.map((point) => [Date.parse(point.visitDate), point.value])));
    const data: uPlot.AlignedData = [
      times.map((time) => time / 1000),
      ...lookup.map((map) => times.map((time) => map.get(time) ?? null)),
    ];
    const chart = new uPlot(
      {
        width: Math.max(node.clientWidth, 280),
        height: 140,
        series: [
          {},
          ...series.map((item) => ({
            label: item.label,
            stroke: item.color,
            width: 2,
          })),
        ],
        scales: { x: { time: true } },
        axes: [{}, { size: 40 }],
        legend: { show: series.length > 1 },
      },
      data,
      node,
    );
    return () => chart.destroy();
  }, [filled, series]);

  if (!filled) {
    return null;
  }
  return (
    <div className="rounded border border-slate-200 bg-white p-2">
      <h3 className="text-xs font-semibold text-slate-600">{title}</h3>
      <div ref={host} />
    </div>
  );
}
