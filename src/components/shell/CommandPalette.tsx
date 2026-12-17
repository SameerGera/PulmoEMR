import { useQuery } from "@tanstack/react-query";
import { useEffect, useMemo, useRef, useState } from "react";
import { Command, CommandEmpty, CommandInput, CommandItem, CommandList } from "@/components/ui/command";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { ageLabel, asIpcError, searchPatients } from "../../lib/ipc";
import { trapTab } from "../../lib/focusTrap";
import { useShell } from "../../stores/shell";

type PaletteItem =
  | { kind: "patient"; id: string; label: string; detail: string }
  | { kind: "create"; label: string }
  | { kind: "settings"; label: string }
  | { kind: "formulary"; label: string }
  | { kind: "rxGroups"; label: string }
  | { kind: "templates"; label: string }
  | { kind: "trends"; label: string }
  | { kind: "vault"; label: string };

export function CommandPalette() {
  const closePalette = useShell((state) => state.closePalette);
  const openCreate = useShell((state) => state.openCreate);
  const showSettings = useShell((state) => state.showSettings);
  const showFormulary = useShell((state) => state.showFormulary);
  const showRxGroups = useShell((state) => state.showRxGroups);
  const showTemplates = useShell((state) => state.showTemplates);
  const showTrends = useShell((state) => state.showTrends);
  const showVault = useShell((state) => state.showVault);
  const patientId = useShell((state) => state.patientId);
  const showPatient = useShell((state) => state.showPatient);
  const inputRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);

  const patients = useQuery({
    queryKey: ["patients", "palette", query],
    queryFn: () => searchPatients(query, query.trim() === "" ? 50 : 20),
  });

  const items = useMemo<PaletteItem[]>(() => {
    const found: PaletteItem[] = (patients.data ?? []).map((patient) => ({
      kind: "patient",
      id: patient.id,
      label: patient.fullName,
      detail: `${patient.uhid} · ${ageLabel(patient.ageYears, patient.dob)} · ${patient.sex}${patient.phone ? ` · ${patient.phone}` : ""}`,
    }));
    if (query.trim() === "") {
      found.push(
        { kind: "create", label: "New patient" },
        { kind: "settings", label: "Settings" },
        { kind: "formulary", label: "Formulary" },
        { kind: "rxGroups", label: "Rx groups" },
        { kind: "templates", label: "Templates" },
      );
      if (patientId) {
        found.push({ kind: "trends", label: "Trends" }, { kind: "vault", label: "Documents" });
      }
    }
    return found;
  }, [patientId, patients.data, query]);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  useEffect(() => {
    setActive(0);
  }, [query]);

  function choose(item: PaletteItem | undefined) {
    if (!item) {
      return;
    }
    if (item.kind === "patient") {
      showPatient(item.id);
      return;
    }
    if (item.kind === "create") {
      openCreate();
      return;
    }
    if (item.kind === "formulary") {
      showFormulary();
      return;
    }
    if (item.kind === "rxGroups") {
      showRxGroups();
      return;
    }
    if (item.kind === "templates") {
      showTemplates();
      return;
    }
    if (item.kind === "trends") {
      showTrends();
      return;
    }
    if (item.kind === "vault") {
      showVault();
      return;
    }
    showSettings();
  }

  const error = patients.error ? asIpcError(patients.error).message : null;

  return (
    <Dialog open onOpenChange={(open) => { if (!open) closePalette(); }}>
      <DialogContent className="top-24 translate-y-0 p-0" onKeyDown={trapTab}>
        <DialogTitle className="sr-only">Search</DialogTitle>
        <Command shouldFilter={false}>
          <CommandInput
            ref={inputRef}
            value={query}
            onValueChange={setQuery}
            placeholder="Name, phone, or UHID"
            aria-label="Search patients"
            onKeyDown={(event) => {
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setActive((index) => Math.min(index + 1, Math.max(items.length - 1, 0)));
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setActive((index) => Math.max(index - 1, 0));
              } else if (event.key === "Enter") {
                event.preventDefault();
                choose(items[active]);
              }
            }}
          />
          {error ? <p className="px-3 py-2 text-sm text-rose-600">{error}</p> : null}
          <CommandList>
            {items.map((item, index) => (
              <CommandItem key={item.kind === "patient" ? item.id : item.kind} data-selected={index === active} onMouseEnter={() => setActive(index)} onSelect={() => choose(item)}>
                <span className="flex flex-col">
                  <span className="font-medium">{item.label}</span>
                  {item.kind === "patient" ? <span className="text-xs text-slate-500">{item.detail}</span> : null}
                </span>
              </CommandItem>
            ))}
            {items.length === 0 && !patients.isFetching ? <CommandEmpty>No patients</CommandEmpty> : null}
          </CommandList>
        </Command>
      </DialogContent>
    </Dialog>
  );
}
