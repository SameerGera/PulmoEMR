import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { toast } from "@/components/ui/toast";
import { ageLabel, archivePatient, asIpcError, deletePatient, searchPatients, type PatientSummary } from "../../lib/ipc";
import { startDraftVisit } from "../visit/startVisit";
import { isRegistrySearchChord } from "../../lib/shortcuts";
import { useShell } from "../../stores/shell";

export function PatientRegistry() {
  const queryClient = useQueryClient();
  const showPatient = useShell((state) => state.showPatient);
  const patientId = useShell((state) => state.patientId);
  const clearPatient = useShell((state) => state.clearPatient);
  const [query, setQuery] = useState("");
  const [includeArchived, setIncludeArchived] = useState(false);
  const [active, setActive] = useState(0);
  const [pendingDelete, setPendingDelete] = useState<PatientSummary | null>(null);
  const [startingId, setStartingId] = useState<string | null>(null);
  const patients = useQuery({
    queryKey: ["patients", "registry", query, includeArchived],
    queryFn: () => searchPatients(query, query.trim() === "" ? 50 : 100, includeArchived),
  });
  const rows = patients.data ?? [];
  const error = patients.error ? asIpcError(patients.error).message : null;

  useEffect(() => {
    document.querySelector("[data-active='true']")?.scrollIntoView({ block: "nearest" });
  }, [active, rows.length]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      const shell = useShell.getState();
      if (shell.view !== "registry" || shell.paletteOpen || shell.formMode || pendingDelete) {
        return;
      }
      const target = event.target;
      const typing = target instanceof HTMLElement && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable);
      if (isRegistrySearchChord(event) && !typing) {
        event.preventDefault();
        document.querySelector<HTMLInputElement>("[aria-label='Filter patients']")?.focus();
        return;
      }
      if (typing) {
        return;
      }
      if (event.key === "ArrowDown") {
        event.preventDefault();
        setActive((index) => Math.min(index + 1, Math.max(rows.length - 1, 0)));
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        setActive((index) => Math.max(index - 1, 0));
      } else if (event.key === "Enter" && !(target instanceof HTMLButtonElement)) {
        event.preventDefault();
        openActive();
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pendingDelete, rows]);

  function openActive() {
    const patient = rows[active];
    if (patient) {
      showPatient(patient.id);
    }
  }

  async function afterChange(id: string, message: string, clearSelection: boolean) {
    if (clearSelection && patientId === id) {
      clearPatient();
    }
    await queryClient.invalidateQueries({ queryKey: ["patients"] });
    await queryClient.invalidateQueries({ queryKey: ["patient"] });
    toast(message);
  }

  const archive = useMutation({
    mutationFn: ({ id, archived }: { id: string; archived: boolean }) => archivePatient(id, archived),
    onSuccess: async (_value, variables) => {
      await afterChange(variables.id, variables.archived ? "Patient archived" : "Patient restored", variables.archived);
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });
  const remove = useMutation({
    mutationFn: (id: string) => deletePatient(id),
    onSuccess: async (_value, id) => {
      setPendingDelete(null);
      await afterChange(id, "Patient deleted", true);
    },
    onError: (err) => toast(asIpcError(err).message, "error"),
  });

  return (
    <section className="flex min-h-0 flex-1 flex-col bg-slate-50 p-4">
      <div className="flex items-center gap-3 rounded-xl border border-slate-200/90 bg-white px-3 py-2 shadow-xs">
        <Input
          value={query}
          onChange={(event) => {
            setQuery(event.target.value);
            setActive(0);
          }}
          onKeyDown={(event) => {
            if (event.key === "ArrowDown") {
              event.preventDefault();
              setActive((index) => Math.min(index + 1, Math.max(rows.length - 1, 0)));
            } else if (event.key === "ArrowUp") {
              event.preventDefault();
              setActive((index) => Math.max(index - 1, 0));
            } else if (event.key === "Enter") {
              event.preventDefault();
              openActive();
            }
          }}
          placeholder="Filter by name, phone, or UHID"
          className=""
          aria-label="Filter patients"
        />
        <label className="flex shrink-0 items-center gap-2 text-xs text-slate-600">
          <input
            type="checkbox"
            checked={includeArchived}
            onChange={(event) => {
              setIncludeArchived(event.target.checked);
              setActive(0);
            }}
          />
          Show archived
        </label>
      </div>
      {error ? <p className="px-3 py-2 text-sm text-red-700">{error}</p> : null}
      <div className="mt-3 min-h-0 flex-1 overflow-auto rounded-xl border border-slate-200/90 bg-white shadow-xs">
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>UHID</TableHead>
              <TableHead>Name</TableHead>
              <TableHead>Age</TableHead>
              <TableHead>Sex</TableHead>
              <TableHead>Phone</TableHead>
              <TableHead> </TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((patient, index) => (
              <TableRow
                key={patient.id}
                tabIndex={0}
                data-active={index === active}
                className="cursor-pointer hover:bg-teal-50"
                onClick={() => showPatient(patient.id)}
                onFocus={() => setActive(index)}
                onKeyDown={(event) => {
                  if (event.key === "Enter") {
                    event.preventDefault();
                    showPatient(patient.id);
                  }
                }}
              >
                <TableCell className="font-mono text-xs">{patient.uhid}</TableCell>
                <TableCell className="max-w-xs truncate">
                  <span className="inline-flex items-center gap-2">
                    {patient.fullName}
                    {patient.archivedAt ? <Badge variant="outline">Archived</Badge> : null}
                  </span>
                </TableCell>
                <TableCell>{ageLabel(patient.ageYears, patient.dob)}</TableCell>
                <TableCell>{patient.sex}</TableCell>
                <TableCell>{patient.phone ?? "—"}</TableCell>
                <TableCell>
                  <div className="flex flex-wrap justify-end gap-1" onClick={(event) => event.stopPropagation()} onKeyDown={(event) => event.stopPropagation()}>
                    <Button type="button" size="sm" variant="outline" onClick={() => showPatient(patient.id)}>
                      View History
                    </Button>
                    {patient.archivedAt ? null : (
                      <Button
                        type="button"
                        size="sm"
                        disabled={startingId === patient.id}
                        onClick={() => {
                          setStartingId(patient.id);
                          void startDraftVisit(patient.id)
                            .catch((err: unknown) => toast(asIpcError(err).message, "error"))
                            .finally(() => setStartingId(null));
                        }}
                      >
                        New Visit
                      </Button>
                    )}
                    {patient.archivedAt ? (
                      <Button type="button" size="sm" variant="ghost" onClick={() => archive.mutate({ id: patient.id, archived: false })}>
                        Restore
                      </Button>
                    ) : (
                      <Button type="button" size="sm" variant="ghost" onClick={() => archive.mutate({ id: patient.id, archived: true })}>
                        Archive
                      </Button>
                    )}
                    {patient.finalizedVisitCount === 0 ? (
                      <Button type="button" size="sm" variant="ghost" onClick={() => setPendingDelete(patient)}>
                        Delete
                      </Button>
                    ) : null}
                  </div>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {rows.length === 0 && !patients.isFetching ? (
          <p className="px-3 py-6 text-sm text-slate-500">No patients</p>
        ) : null}
      </div>
      {pendingDelete ? (
        <Dialog open onOpenChange={(open) => { if (!open) setPendingDelete(null); }}>
          <DialogContent>
            <DialogHeader>
              <DialogTitle>Delete patient</DialogTitle>
            </DialogHeader>
            <p className="px-3 py-2 text-sm text-slate-700">
              Permanently delete {pendingDelete.fullName} ({pendingDelete.uhid})? Draft visits and attachments will be removed.
            </p>
            <DialogFooter>
              <Button type="button" variant="outline" onClick={() => setPendingDelete(null)}>Cancel</Button>
              <Button type="button" variant="destructive" disabled={remove.isPending} onClick={() => remove.mutate(pendingDelete.id)}>
                Delete
              </Button>
            </DialogFooter>
          </DialogContent>
        </Dialog>
      ) : null}
    </section>
  );
}
