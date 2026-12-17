import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import {
  asIpcError,
  createPatient,
  getPatient,
  updatePatient,
  type PatientInput,
  type Sex,
  type SmokingStatus,
} from "../../lib/ipc";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Popover, PopoverContent, PopoverTrigger } from "@/components/ui/popover";
import { Sheet, SheetContent, SheetHeader, SheetTitle } from "@/components/ui/sheet";
import { trapTab } from "../../lib/focusTrap";
import { useShell } from "../../stores/shell";

type Saver = (() => void) | null;

type Props = {
  registerSaver: (saver: Saver) => void;
};

const EMPTY: PatientInput = {
  fullName: "",
  phone: null,
  sex: "M",
  dob: null,
  ageYears: null,
  address: null,
  allergiesText: "",
  chronicConditionsText: "",
  smokingStatus: "unknown",
  smokingPackYears: null,
};

export function PatientForm({ registerSaver }: Props) {
  const formMode = useShell((state) => state.formMode);
  const patientId = useShell((state) => state.patientId);
  const closeForm = useShell((state) => state.closeForm);
  const showPatient = useShell((state) => state.showPatient);
  const queryClient = useQueryClient();
  const [draft, setDraft] = useState<PatientInput>(EMPTY);
  const [error, setError] = useState<string | null>(null);
  const [cigsPerDay, setCigsPerDay] = useState("");
  const [yearsSmoked, setYearsSmoked] = useState("");

  const existing = useQuery({
    queryKey: ["patient", patientId],
    queryFn: () => getPatient(patientId ?? ""),
    enabled: formMode === "edit" && Boolean(patientId),
  });

  useEffect(() => {
    if (formMode === "create") {
      setDraft(EMPTY);
      setError(null);
    }
  }, [formMode]);

  useEffect(() => {
    if (formMode === "edit" && existing.data) {
      const row = existing.data;
      setDraft({
        fullName: row.fullName,
        phone: row.phone,
        sex: row.sex,
        dob: row.dob,
        ageYears: row.ageYears,
        address: row.address,
        allergiesText: row.allergiesText,
        chronicConditionsText: row.chronicConditionsText,
        smokingStatus: row.smokingStatus,
        smokingPackYears: row.smokingPackYears,
      });
    }
  }, [formMode, existing.data]);

  const save = useMutation({
    mutationFn: async (input: PatientInput) => {
      if (formMode === "edit" && patientId) {
        return updatePatient(patientId, input);
      }
      return createPatient(input);
    },
    onSuccess: async (patient) => {
      await queryClient.invalidateQueries({ queryKey: ["patients"] });
      await queryClient.invalidateQueries({ queryKey: ["patient", patient.id] });
      showPatient(patient.id);
    },
    onError: (err) => setError(asIpcError(err).message),
  });

  function submit() {
    setError(null);
    save.mutate(draft);
  }

  useEffect(() => {
    registerSaver(() => submit());
    return () => registerSaver(null);
  }, [draft, formMode, patientId, registerSaver]);

  if (!formMode) {
    return null;
  }

  return (
    <Sheet open={Boolean(formMode)} onOpenChange={(open) => { if (!open) closeForm(); }}>
      <SheetContent className="overflow-auto">
      <SheetHeader>
        <SheetTitle>{formMode === "create" ? "New patient" : `Edit ${existing.data?.uhid ?? "patient"}`}</SheetTitle>
      </SheetHeader>
      <form
        role="dialog"
        className="flex min-h-0 flex-1 flex-col"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
        onKeyDown={trapTab}
      >
        <div className="grid grid-cols-2 gap-2 p-3 text-sm">
          <label className="col-span-2 flex flex-col gap-1">
            Name
            <input
              autoFocus
              required
              value={draft.fullName}
              onChange={(event) => setDraft({ ...draft, fullName: event.target.value })}
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="flex flex-col gap-1">
            Phone
            <input
              value={draft.phone ?? ""}
              onChange={(event) => setDraft({ ...draft, phone: event.target.value || null })}
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="flex flex-col gap-1">
            Sex
            <select
              value={draft.sex}
              onChange={(event) => setDraft({ ...draft, sex: event.target.value as Sex })}
              className="rounded border border-slate-300 px-2 py-1"
            >
              <option value="M">M</option>
              <option value="F">F</option>
              <option value="O">O</option>
            </select>
          </label>
          <label className="flex flex-col gap-1">
            DOB
            <input
              value={draft.dob ?? ""}
              onChange={(event) => setDraft({ ...draft, dob: event.target.value || null })}
              placeholder="YYYY-MM-DD"
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="flex flex-col gap-1">
            Age (years)
            <input
              value={draft.ageYears ?? ""}
              onChange={(event) => {
                const raw = event.target.value.trim();
                if (raw === "") {
                  setDraft({ ...draft, ageYears: null });
                  return;
                }
                if (/^\d{1,3}$/.test(raw)) {
                  setDraft({ ...draft, ageYears: Number(raw) });
                }
              }}
              inputMode="numeric"
              placeholder="Blank if unknown"
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="col-span-2 flex flex-col gap-1">
            Address
            <input
              value={draft.address ?? ""}
              onChange={(event) => setDraft({ ...draft, address: event.target.value || null })}
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="col-span-2 flex flex-col gap-1">
            Allergies
            <input
              value={draft.allergiesText}
              onChange={(event) => setDraft({ ...draft, allergiesText: event.target.value })}
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="col-span-2 flex flex-col gap-1">
            Chronic conditions
            <input
              value={draft.chronicConditionsText}
              onChange={(event) => setDraft({ ...draft, chronicConditionsText: event.target.value })}
              className="rounded border border-slate-300 px-2 py-1"
            />
          </label>
          <label className="flex flex-col gap-1">
            Smoking
            <select
              value={draft.smokingStatus}
              onChange={(event) => {
                const smokingStatus = event.target.value as SmokingStatus;
                setDraft({
                  ...draft,
                  smokingStatus,
                  smokingPackYears: smokingStatus === "never" ? null : draft.smokingPackYears,
                });
              }}
              className="rounded border border-slate-300 px-2 py-1"
            >
              <option value="unknown">Unknown</option>
              <option value="never">Never</option>
              <option value="former">Former</option>
              <option value="current">Current</option>
            </select>
          </label>
          <label className="flex flex-col gap-1">
            <span className="flex items-center justify-between">
              Pack-years
              <Popover>
                <PopoverTrigger className="text-xs text-teal-700">Calculate</PopoverTrigger>
                <PopoverContent>
                  <div className="space-y-2">
                    <Label>Cigarettes per day</Label>
                    <Input value={cigsPerDay} inputMode="decimal" onChange={(event) => setCigsPerDay(event.target.value)} />
                    <Label>Years smoked</Label>
                    <Input value={yearsSmoked} inputMode="decimal" onChange={(event) => setYearsSmoked(event.target.value)} />
                    <Button
                      type="button"
                      size="sm"
                      onClick={() => {
                        const cigs = Number(cigsPerDay);
                        const years = Number(yearsSmoked);
                        if (!Number.isFinite(cigs) || !Number.isFinite(years) || cigs < 0 || years < 0) {
                          return;
                        }
                        const packYears = Math.round((cigs / 20) * years * 10) / 10;
                        setDraft({ ...draft, smokingPackYears: packYears, smokingStatus: draft.smokingStatus === "never" ? "former" : draft.smokingStatus });
                      }}
                    >
                      Fill pack-years
                    </Button>
                  </div>
                </PopoverContent>
              </Popover>
            </span>
            <input
              value={draft.smokingStatus === "never" ? "" : (draft.smokingPackYears ?? "")}
              disabled={draft.smokingStatus === "never"}
              onChange={(event) => {
                const raw = event.target.value.trim();
                if (raw === "") {
                  setDraft({ ...draft, smokingPackYears: null });
                  return;
                }
                if (/^\d{1,3}(\.\d{0,2})?$/.test(raw) && !raw.endsWith(".")) {
                  setDraft({ ...draft, smokingPackYears: Number(raw) });
                }
              }}
              inputMode="decimal"
              className="rounded border border-slate-300 px-2 py-1 disabled:bg-slate-100"
            />
          </label>
        </div>
        {error ? <p className="px-3 pb-2 text-sm text-red-700">{error}</p> : null}
        {existing.error ? <p className="px-3 pb-2 text-sm text-red-700">{asIpcError(existing.error).message}</p> : null}
        <div className="flex justify-end gap-2 border-t border-slate-200 px-3 py-2">
          <Button type="button" variant="outline" onClick={closeForm}>Cancel</Button>
          <Button type="submit" disabled={save.isPending}>Save</Button>
        </div>
      </form>
      </SheetContent>
    </Sheet>
  );
}
