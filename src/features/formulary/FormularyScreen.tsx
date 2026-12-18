import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useMemo, useState } from "react";
import { Star } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  FORMULATIONS,
  asIpcError,
  createFormularyDrug,
  listFormulary,
  setFormularyActive,
  toggleFormularyFavorite,
  updateFormularyDrug,
  type FormularyDrug,
  type FormularyInput,
  type Formulation,
} from "../../lib/ipc";

type Saver = (() => void) | null;

const EMPTY: FormularyInput = {
  brandName: "",
  genericSalt: "",
  formulation: "TAB",
  strength: "",
  defaultDosage: "",
  defaultTiming: "",
  defaultDurationDays: null,
  defaultDeviceInstruction: "",
  isFavorite: false,
};

function toInput(drug: FormularyDrug): FormularyInput {
  return {
    brandName: drug.brandName,
    genericSalt: drug.genericSalt,
    formulation: drug.formulation,
    strength: drug.strength,
    defaultDosage: drug.defaultDosage,
    defaultTiming: drug.defaultTiming,
    defaultDurationDays: drug.defaultDurationDays,
    defaultDeviceInstruction: drug.defaultDeviceInstruction,
    isFavorite: drug.isFavorite,
  };
}

export function FormularyScreen({ registerSaver, saveEnabled }: { registerSaver: (saver: Saver) => void; saveEnabled: boolean }) {
  const queryClient = useQueryClient();
  const [filter, setFilter] = useState("");
  const [showInactive, setShowInactive] = useState(false);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<FormularyInput>(EMPTY);
  const [activeFlag, setActiveFlag] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const drugs = useQuery({
    queryKey: ["formulary", filter, showInactive],
    queryFn: () => listFormulary(filter, false, showInactive, 500),
  });

  const visible = useMemo(() => drugs.data ?? [], [drugs.data]);

  useEffect(() => {
    const selected = visible.find((drug) => drug.id === selectedId);
    if (selected) {
      setDraft(toInput(selected));
      setActiveFlag(selected.isActive);
    }
  }, [selectedId, visible]);

  const save = useMutation({
    mutationFn: async () => {
      const saved = selectedId ? await updateFormularyDrug(selectedId, draft) : await createFormularyDrug(draft);
      if (saved.isActive !== activeFlag) {
        return setFormularyActive(saved.id, activeFlag);
      }
      return saved;
    },
    onSuccess: async (drug) => {
      setSelectedId(drug.id);
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ["formulary"] });
    },
    onError: (err) => setError(asIpcError(err).message),
  });

  function submit() {
    setError(null);
    save.mutate();
  }

  useEffect(() => {
    if (!saveEnabled) {
      return;
    }
    registerSaver(() => submit());
    return () => registerSaver(null);
  }, [draft, activeFlag, selectedId, registerSaver, saveEnabled]);

  return (
    <section className="grid min-h-0 flex-1 grid-cols-[22rem_1fr] bg-slate-50">
      <div className="flex min-h-0 flex-col border-r border-slate-200 bg-white">
        <div className="space-y-2 border-b border-slate-200 p-2">
          <Input
            value={filter}
            onChange={(event) => setFilter(event.target.value)}
            placeholder="Filter brand or salt"
            aria-label="Filter formulary"
          />
          <label className="flex items-center gap-2 text-xs text-slate-600">
            <input type="checkbox" checked={showInactive} onChange={(event) => setShowInactive(event.target.checked)} />
            Show inactive
          </label>
          <Button
            type="button"
            size="sm"
            onClick={() => {
              setSelectedId(null);
              setDraft(EMPTY);
              setActiveFlag(true);
              setError(null);
            }}
          >
            New drug
          </Button>
        </div>
        {drugs.error ? <p className="px-2 py-1 text-sm text-red-700">{asIpcError(drugs.error).message}</p> : null}
        <ul className="min-h-0 flex-1 divide-y divide-slate-100 overflow-auto">
          {visible.map((drug) => (
            <li key={drug.id}>
              <button
                type="button"
                onClick={() => setSelectedId(drug.id)}
                className={`block w-full border-l-2 px-2 py-1.5 text-left text-sm transition-colors duration-150 hover:bg-slate-50 ${drug.id === selectedId ? "border-l-teal-600 bg-teal-50/70" : "border-l-transparent"} ${drug.isActive ? "" : "text-slate-400"}`}
              >
                <span className="flex items-center gap-1 font-medium">
                  {drug.isFavorite ? <Star size={12} className="fill-amber-400 text-amber-500" aria-label="Favorite" /> : null}
                  {drug.brandName}
                </span>
                <span className="mt-0.5 flex items-center gap-1 text-xs text-slate-500">
                  <Badge className={drug.formulation === "MDI" || drug.formulation === "DPI" || drug.formulation === "RESPULE" ? "bg-teal-50 text-teal-800" : drug.formulation === "TAB" || drug.formulation === "CAP" ? "bg-slate-100 text-slate-700" : "bg-sky-50 text-sky-800"}>{drug.formulation}</Badge>
                  {drug.strength}
                </span>
                <span className="block text-xs text-slate-500">{drug.genericSalt}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div className="min-h-0 overflow-auto p-6">
      <form
        className="grid max-w-2xl content-start gap-2 rounded-xl border border-slate-200/90 bg-white p-4 text-sm shadow-xs"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <h1 className="text-base font-semibold">{selectedId ? "Edit drug" : "New drug"}</h1>
        <label className="flex flex-col gap-1">
          Brand
          <input value={draft.brandName} onChange={(event) => setDraft({ ...draft, brandName: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex flex-col gap-1">
          Generic salt
          <input value={draft.genericSalt} onChange={(event) => setDraft({ ...draft, genericSalt: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1">
            Formulation
            <select
              value={draft.formulation}
              onChange={(event) => setDraft({ ...draft, formulation: event.target.value as Formulation })}
              className="rounded border border-slate-300 px-2 py-1"
            >
              {FORMULATIONS.map((item) => (
                <option key={item}>{item}</option>
              ))}
            </select>
          </label>
          <label className="flex flex-col gap-1">
            Strength
            <input value={draft.strength} onChange={(event) => setDraft({ ...draft, strength: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
          </label>
          <label className="flex flex-col gap-1">
            Default dose
            <input value={draft.defaultDosage} onChange={(event) => setDraft({ ...draft, defaultDosage: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
          </label>
          <label className="flex flex-col gap-1">
            Timing
            <input value={draft.defaultTiming} onChange={(event) => setDraft({ ...draft, defaultTiming: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
          </label>
        </div>
        <label className="flex flex-col gap-1">
          Duration days
          <input
            value={draft.defaultDurationDays ?? ""}
            onChange={(event) => {
              const raw = event.target.value;
              setDraft({ ...draft, defaultDurationDays: raw === "" ? null : Number(raw) });
            }}
            inputMode="numeric"
            className="rounded border border-slate-300 px-2 py-1"
          />
        </label>
        <label className="flex flex-col gap-1">
          Device instruction
          <input value={draft.defaultDeviceInstruction} onChange={(event) => setDraft({ ...draft, defaultDeviceInstruction: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={draft.isFavorite} onChange={(event) => setDraft({ ...draft, isFavorite: event.target.checked })} />
          Favorite
        </label>
        <label className="flex items-center gap-2">
          <input type="checkbox" checked={activeFlag} onChange={(event) => setActiveFlag(event.target.checked)} />
          Active
        </label>
        {selectedId ? (
          <button
            type="button"
            className="w-fit rounded border border-slate-300 px-2 py-1"
            onClick={() => {
              toggleFormularyFavorite(selectedId)
                .then(async (drug) => {
                  setDraft(toInput(drug));
                  await queryClient.invalidateQueries({ queryKey: ["formulary"] });
                })
                .catch((err: unknown) => setError(asIpcError(err).message));
            }}
          >
            Toggle favorite now
          </button>
        ) : null}
        {error ? <p className="text-red-700">{error}</p> : null}
        <div className="flex justify-end border-t border-slate-100 pt-3">
          <Button type="submit" className="w-auto px-6" disabled={save.isPending}>Save</Button>
        </div>
      </form>
      </div>
    </section>
  );
}
