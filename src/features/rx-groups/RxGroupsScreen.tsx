import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Autocomplete } from "../../components/ui/Autocomplete";
import { Button } from "@/components/ui/button";
import {
  asIpcError,
  deleteRxGroup,
  getRxGroup,
  listFormulary,
  listRxGroups,
  saveRxGroup,
  type FormularyDrug,
  type RxGroupItemInput,
  type TaperStep,
} from "../../lib/ipc";

type Saver = (() => void) | null;

type EditorItem = RxGroupItemInput & { key: string };

const EMPTY_ITEM = {
  name: "",
  category: "Pulmonology",
  description: "",
};

function blankStep(order: number): TaperStep {
  return { stepOrder: order, doseText: "", durationDays: 5 };
}

export function RxGroupsScreen({ registerSaver, saveEnabled }: { registerSaver: (saver: Saver) => void; saveEnabled: boolean }) {
  const queryClient = useQueryClient();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [meta, setMeta] = useState(EMPTY_ITEM);
  const [items, setItems] = useState<EditorItem[]>([]);
  const [drugQuery, setDrugQuery] = useState("");
  const [error, setError] = useState<string | null>(null);

  const groups = useQuery({ queryKey: ["rx-groups"], queryFn: () => listRxGroups("") });
  const catalog = useQuery({
    queryKey: ["formulary", "active-cache"],
    queryFn: () => listFormulary("", false, false, 500),
  });
  const detail = useQuery({
    queryKey: ["rx-group", selectedId],
    queryFn: () => getRxGroup(selectedId ?? ""),
    enabled: Boolean(selectedId),
  });

  useEffect(() => {
    if (!detail.data || detail.data.id !== selectedId) {
      return;
    }
    setMeta({
      name: detail.data.name,
      category: detail.data.category,
      description: detail.data.description,
    });
    setItems(
      detail.data.items.map((item) => ({
        key: item.id,
        formularyId: item.formularyId,
        brandName: item.brandName,
        genericSalt: item.genericSalt,
        formulation: item.formulation,
        strength: item.strength,
        isTapered: item.taperSteps.length > 0,
        dosagePattern: item.dosagePattern,
        timing: item.timing,
        deviceInstruction: item.deviceInstruction,
        durationDays: item.durationDays,
        taperSteps: item.taperSteps,
      })),
    );
  }, [detail.data, selectedId]);

  const needle = drugQuery.trim().toLowerCase();
  const matches = (catalog.data ?? []).filter((drug) => {
    if (!needle) {
      return false;
    }
    return drug.brandName.toLowerCase().includes(needle) || drug.genericSalt.toLowerCase().includes(needle);
  });

  function addDrug(drug: FormularyDrug) {
    setItems((current) => [
      ...current,
      {
        key: crypto.randomUUID(),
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
        taperSteps: [],
      },
    ]);
    setDrugQuery("");
  }

  const save = useMutation({
    mutationFn: () =>
      saveRxGroup({
        id: selectedId,
        name: meta.name,
        category: meta.category,
        description: meta.description,
        items: items.map((item) => ({
          ...item,
          isTapered: item.taperSteps.length > 0,
          taperSteps: item.taperSteps.map((step, index) => ({ ...step, stepOrder: index + 1 })),
        })),
      }),
    onSuccess: async (group) => {
      setSelectedId(group.id);
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ["rx-groups"] });
      await queryClient.invalidateQueries({ queryKey: ["rx-group", group.id] });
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
  }, [meta, items, selectedId, registerSaver, saveEnabled]);

  return (
    <section className="grid min-h-0 flex-1 grid-cols-[18rem_1fr] bg-slate-50">
      <div className="flex min-h-0 flex-col border-r border-slate-200 bg-white">
        <Button
          type="button"
          size="sm"
          className="m-2"
          onClick={() => {
            setSelectedId(null);
            setMeta(EMPTY_ITEM);
            setItems([]);
            setError(null);
          }}
        >
          New group
        </Button>
        <ul className="min-h-0 flex-1 divide-y divide-slate-100 overflow-auto">
          {(groups.data ?? []).map((group) => (
            <li key={group.id}>
              <button
                type="button"
                onClick={() => setSelectedId(group.id)}
                className={`block w-full border-l-2 px-2 py-1.5 text-left text-sm transition-colors duration-150 hover:bg-slate-50 ${group.id === selectedId ? "border-l-teal-600 bg-teal-50/70" : "border-l-transparent"}`}
              >
                {group.name}
                <span className="block text-xs text-slate-500">{group.category}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
      <div className="min-h-0 overflow-auto p-6">
      <form
        className="max-w-2xl space-y-2 rounded-xl border border-slate-200/90 bg-white p-4 text-sm shadow-xs"
        onSubmit={(event) => {
          event.preventDefault();
          submit();
        }}
      >
        <h1 className="text-base font-semibold">{selectedId ? "Edit Rx group" : "New Rx group"}</h1>
        <div className="grid grid-cols-2 gap-2">
          <label className="flex flex-col gap-1">
            Name
            <input value={meta.name} onChange={(event) => setMeta({ ...meta, name: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
          </label>
          <label className="flex flex-col gap-1">
            Category
            <input value={meta.category} onChange={(event) => setMeta({ ...meta, category: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
          </label>
        </div>
        <label className="flex flex-col gap-1">
          Description
          <input value={meta.description} onChange={(event) => setMeta({ ...meta, description: event.target.value })} className="rounded border border-slate-300 px-2 py-1" />
        </label>
        <Autocomplete
          query={drugQuery}
          onQueryChange={setDrugQuery}
          items={matches.slice(0, 12)}
          itemKey={(drug) => drug.id}
          onSelect={addDrug}
          placeholder="Add drug by brand or salt"
          ariaLabel="Add drug to Rx group"
          renderItem={(drug) => (
            <span>
              <span className="font-medium">{drug.brandName}</span>
              <span className="ml-2 text-xs text-slate-500">
                {drug.genericSalt} · {drug.formulation} {drug.strength} · {drug.defaultDosage}
              </span>
            </span>
          )}
        />
        <ul className="space-y-2">
          {items.map((item, index) => (
            <li key={item.key} className="rounded border border-slate-200 p-2">
              <div className="flex items-center justify-between gap-2">
                <div>
                  <span className="font-medium">{item.brandName}</span>
                  <span className="ml-2 text-xs text-slate-500">
                    {item.genericSalt} · {item.formulation} {item.strength}
                  </span>
                </div>
                <div className="flex gap-1">
                  <button type="button" className="rounded border border-slate-300 px-2" onClick={() => move(index, -1)} disabled={index === 0}>
                    Up
                  </button>
                  <button type="button" className="rounded border border-slate-300 px-2" onClick={() => move(index, 1)} disabled={index === items.length - 1}>
                    Down
                  </button>
                  <button type="button" className="rounded border border-slate-300 px-2" onClick={() => setItems(items.filter((row) => row.key !== item.key))}>
                    Remove
                  </button>
                </div>
              </div>
              <div className="mt-2 grid grid-cols-3 gap-2">
                <input value={item.dosagePattern} onChange={(event) => patch(item.key, { dosagePattern: event.target.value })} placeholder="Dose" className="rounded border border-slate-300 px-2 py-1" />
                <input value={item.timing} onChange={(event) => patch(item.key, { timing: event.target.value })} placeholder="Timing" className="rounded border border-slate-300 px-2 py-1" />
                <input
                  value={item.durationDays ?? ""}
                  onChange={(event) => patch(item.key, { durationDays: event.target.value === "" ? null : Number(event.target.value) })}
                  placeholder="Days"
                  className="rounded border border-slate-300 px-2 py-1"
                />
              </div>
              <input value={item.deviceInstruction} onChange={(event) => patch(item.key, { deviceInstruction: event.target.value })} placeholder="Device instruction" className="mt-2 w-full rounded border border-slate-300 px-2 py-1" />
              <label className="mt-2 flex items-center gap-2">
                <input
                  type="checkbox"
                  checked={item.taperSteps.length > 0}
                  onChange={(event) =>
                    patch(item.key, {
                      isTapered: event.target.checked,
                      taperSteps: event.target.checked ? [blankStep(1)] : [],
                    })
                  }
                />
                Taper
              </label>
              {item.taperSteps.map((step, stepIndex) => (
                <div key={`${item.key}-${stepIndex}`} className="mt-1 grid grid-cols-[1fr_6rem_auto] gap-2">
                  <input
                    value={step.doseText}
                    onChange={(event) => replaceStep(item.key, stepIndex, { ...step, doseText: event.target.value })}
                    placeholder="Dose text"
                    className="rounded border border-slate-300 px-2 py-1"
                  />
                  <input
                    value={step.durationDays}
                    onChange={(event) => replaceStep(item.key, stepIndex, { ...step, durationDays: Number(event.target.value) })}
                    inputMode="numeric"
                    className="rounded border border-slate-300 px-2 py-1"
                  />
                  <button type="button" className="rounded border border-slate-300 px-2" onClick={() => removeStep(item.key, stepIndex)}>
                    Step
                  </button>
                </div>
              ))}
              {item.taperSteps.length > 0 ? (
                <button type="button" className="mt-1 rounded border border-slate-300 px-2 py-1" onClick={() => patch(item.key, { taperSteps: [...item.taperSteps, blankStep(item.taperSteps.length + 1)] })}>
                  Add taper step
                </button>
              ) : null}
            </li>
          ))}
        </ul>
        {error ? <p className="text-red-700">{error}</p> : null}
        <div className="flex justify-end gap-2 border-t border-slate-100 pt-3">
          <Button type="submit" className="w-auto px-6" disabled={save.isPending}>Save</Button>
          {selectedId ? (
            <button
              type="button"
              className="rounded border border-slate-300 px-3 py-1"
              onClick={() => {
                if (!window.confirm("Delete this Rx group?")) {
                  return;
                }
                deleteRxGroup(selectedId)
                  .then(async () => {
                    setSelectedId(null);
                    setMeta(EMPTY_ITEM);
                    setItems([]);
                    await queryClient.invalidateQueries({ queryKey: ["rx-groups"] });
                  })
                  .catch((err: unknown) => setError(asIpcError(err).message));
              }}
            >
              Delete
            </button>
          ) : null}
        </div>
      </form>
      </div>
    </section>
  );

  function patch(key: string, partial: Partial<EditorItem>) {
    setItems((current) => current.map((item) => (item.key === key ? { ...item, ...partial } : item)));
  }

  function move(index: number, delta: number) {
    setItems((current) => {
      const next = [...current];
      const target = index + delta;
      const row = next[index];
      const swap = next[target];
      if (!row || !swap) {
        return current;
      }
      next[index] = swap;
      next[target] = row;
      return next;
    });
  }

  function replaceStep(key: string, stepIndex: number, step: TaperStep) {
    setItems((current) =>
      current.map((item) => {
        if (item.key !== key) {
          return item;
        }
        const taperSteps = item.taperSteps.map((existing, index) => (index === stepIndex ? step : existing));
        return { ...item, taperSteps, isTapered: taperSteps.length > 0 };
      }),
    );
  }

  function removeStep(key: string, stepIndex: number) {
    setItems((current) =>
      current.map((item) => {
        if (item.key !== key) {
          return item;
        }
        const taperSteps = item.taperSteps.filter((_, index) => index !== stepIndex);
        return { ...item, taperSteps, isTapered: taperSteps.length > 0 };
      }),
    );
  }
}
