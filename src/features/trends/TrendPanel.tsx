import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import uPlot from "uplot";
import "uplot/dist/uPlot.min.css";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { asIpcError, getPatientTrends, type TrendPoint } from "../../lib/ipc";

const TEAL = "#0f766e";
const SLATE = "#334155";

export function TrendPanel({ patientId }: { patientId: string }) {
  const trends = useQuery({
    queryKey: ["trends", patientId],
    queryFn: () => getPatientTrends(patientId),
    enabled: Boolean(patientId),
  });

  if (trends.isLoading) {
    return <p className="text-sm text-slate-500">Loading trends</p>;
  }
  if (trends.error || !trends.data) {
    return <p className="text-sm text-red-700">{asIpcError(trends.error).message}</p>;
  }
  const data = trends.data;
  const empty = data.fev1Pre.length + data.fev1Post.length + data.pefr.length + data.spo2.length + data.systolic.length + data.weight.length === 0;

  return (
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
