import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { toast } from "@/components/ui/toast";
import { CloudBackupCard } from "./CloudBackupCard";
import {
  asIpcError,
  getClinicSettings,
  updateClinicSettings,
  type PaperSize,
  type UpdateClinicSettings,
} from "../../lib/ipc";

type Saver = (() => void) | null;

type Props = {
  registerSaver: (saver: Saver) => void;
  saveEnabled: boolean;
};

const EMPTY: UpdateClinicSettings = {
  doctorName: "",
  qualifications: "",
  registrationNo: "",
  clinicName: "",
  clinicAddress: "",
  clinicPhone: "",
  paperSize: "A4",
  useDigitalHeader: true,
  marginTopMm: 15,
  marginBottomMm: 15,
  marginLeftMm: 12,
  marginRightMm: 12,
};

function pageSize(paper: PaperSize): { width: number; height: number } {
  return paper === "A4" ? { width: 210, height: 297 } : { width: 148, height: 210 };
}

export function SettingsScreen({ registerSaver, saveEnabled }: Props) {
  const queryClient = useQueryClient();
  const settings = useQuery({ queryKey: ["settings"], queryFn: getClinicSettings });
  const [draft, setDraft] = useState<UpdateClinicSettings>(EMPTY);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!settings.data) {
      return;
    }
    const row = settings.data;
    setDraft({
      doctorName: row.doctorName,
      qualifications: row.qualifications,
      registrationNo: row.registrationNo,
      clinicName: row.clinicName,
      clinicAddress: row.clinicAddress,
      clinicPhone: row.clinicPhone,
      paperSize: row.paperSize,
      useDigitalHeader: row.useDigitalHeader,
      marginTopMm: row.marginTopMm,
      marginBottomMm: row.marginBottomMm,
      marginLeftMm: row.marginLeftMm,
      marginRightMm: row.marginRightMm,
    });
  }, [settings.data]);

  const save = useMutation({
    mutationFn: updateClinicSettings,
    onSuccess: async (row) => {
      toast("Settings saved");
      queryClient.setQueryData(["settings"], row);
      setError(null);
    },
    onError: (err) => {
      const ipc = asIpcError(err);
      toast(ipc.message, "error");
      setError(ipc.message);
    },
  });

  function submit() {
    if (
      !Number.isFinite(draft.marginTopMm) ||
      !Number.isFinite(draft.marginBottomMm) ||
      !Number.isFinite(draft.marginLeftMm) ||
      !Number.isFinite(draft.marginRightMm)
    ) {
      setError("Each margin must be a number of millimetres");
      return;
    }
    setError(null);
    save.mutate(draft);
  }

  useEffect(() => {
    if (!saveEnabled) {
      return;
    }
    registerSaver(() => submit());
    return () => registerSaver(null);
  }, [draft, registerSaver, saveEnabled]);

  const page = pageSize(draft.paperSize);
  const printableWidth = page.width - draft.marginLeftMm - draft.marginRightMm;
  const printableHeight = page.height - draft.marginTopMm - draft.marginBottomMm;
  const marginsOk =
    Number.isFinite(printableWidth) &&
    Number.isFinite(printableHeight) &&
    draft.marginTopMm >= 0 &&
    draft.marginBottomMm >= 0 &&
    draft.marginLeftMm >= 0 &&
    draft.marginRightMm >= 0 &&
    printableWidth >= 40 &&
    printableHeight >= 50;

  function setMargin(key: "marginTopMm" | "marginBottomMm" | "marginLeftMm" | "marginRightMm", raw: string) {
    const value = raw === "" ? Number.NaN : Number(raw);
    setDraft({ ...draft, [key]: value });
  }

  return (
    <section className="min-h-0 flex-1 overflow-auto bg-slate-50 p-6">
      <h1 className="mb-3 text-base font-semibold">Clinic settings</h1>
      {settings.error ? <p className="mb-2 text-sm text-red-700">{asIpcError(settings.error).message}</p> : null}
      <Card className="max-w-2xl">
      <CardContent className="pt-3">
      <form
        className="grid grid-cols-2 gap-2 text-sm"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <label className="flex flex-col gap-1">
          Doctor
          <input value={draft.doctorName} onChange={(event) => setDraft({ ...draft, doctorName: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Qualifications
          <input value={draft.qualifications} onChange={(event) => setDraft({ ...draft, qualifications: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Registration no.
          <input value={draft.registrationNo} onChange={(event) => setDraft({ ...draft, registrationNo: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Clinic phone
          <input value={draft.clinicPhone} onChange={(event) => setDraft({ ...draft, clinicPhone: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="col-span-2 flex flex-col gap-1">
          Clinic name
          <input value={draft.clinicName} onChange={(event) => setDraft({ ...draft, clinicName: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="col-span-2 flex flex-col gap-1">
          Address
          <input value={draft.clinicAddress} onChange={(event) => setDraft({ ...draft, clinicAddress: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Paper
          <select
            value={draft.paperSize}
            onChange={(event) => setDraft({ ...draft, paperSize: event.target.value as PaperSize })}
            className="rounded border border-slate-300 px-2 py-1"
          >
            <option value="A4">A4</option>
            <option value="A5">A5</option>
          </select>
        </label>
        <label className="flex items-end gap-2 pb-1">
          <input
            type="checkbox"
            checked={draft.useDigitalHeader}
            onChange={(event) => setDraft({ ...draft, useDigitalHeader: event.target.checked })}
          />
          Digital header
        </label>
        <label className="flex flex-col gap-1">
          Top mm
          <input value={Number.isFinite(draft.marginTopMm) ? draft.marginTopMm : ""} onChange={(event) => setMargin("marginTopMm", event.target.value)} inputMode="decimal" className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Bottom mm
          <input value={Number.isFinite(draft.marginBottomMm) ? draft.marginBottomMm : ""} onChange={(event) => setMargin("marginBottomMm", event.target.value)} inputMode="decimal" className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Left mm
          <input value={Number.isFinite(draft.marginLeftMm) ? draft.marginLeftMm : ""} onChange={(event) => setMargin("marginLeftMm", event.target.value)} inputMode="decimal" className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Right mm
          <input value={Number.isFinite(draft.marginRightMm) ? draft.marginRightMm : ""} onChange={(event) => setMargin("marginRightMm", event.target.value)} inputMode="decimal" className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <p className={`col-span-2 text-xs ${marginsOk ? "text-slate-500" : "text-red-700"}`}>
          Printable area {Number.isFinite(printableWidth) ? printableWidth.toFixed(1) : "—"} × {Number.isFinite(printableHeight) ? printableHeight.toFixed(1) : "—"} mm. Width must be at least 40 mm and height at least 50 mm.
        </p>
        {error ? <p className="col-span-2 text-sm text-red-700">{error}</p> : null}
        <div className="col-span-2 flex justify-end border-t border-slate-100 pt-3">
          <Button type="submit" className="w-auto px-6" disabled={save.isPending || !settings.data}>
            {save.isSuccess ? "Saved" : "Save"}
          </Button>
        </div>
      </form>
      </CardContent>
      </Card>
      <CloudBackupCard />
    </section>
  );
}
