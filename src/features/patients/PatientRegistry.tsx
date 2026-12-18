import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { ageLabel, asIpcError, searchPatients } from "../../lib/ipc";
import { useShell } from "../../stores/shell";

export function PatientRegistry() {
  const showPatient = useShell((state) => state.showPatient);
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const patients = useQuery({
    queryKey: ["patients", "registry", query],
    queryFn: () => searchPatients(query, query.trim() === "" ? 50 : 100),
  });
  const rows = patients.data ?? [];
  const error = patients.error ? asIpcError(patients.error).message : null;

  function openActive() {
    const patient = rows[active];
    if (patient) {
      showPatient(patient.id);
    }
  }

  return (
    <section className="flex min-h-0 flex-1 flex-col bg-slate-50 p-4">
      <div className="rounded-xl border border-slate-200/90 bg-white px-3 py-2 shadow-xs">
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
            </TableRow>
          </TableHeader>
          <TableBody>
            {rows.map((patient, index) => (
              <TableRow
                key={patient.id}
                tabIndex={0}
                data-active={index === active}
                className="cursor-pointer"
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
                <TableCell className="max-w-xs truncate">{patient.fullName}</TableCell>
                <TableCell>{ageLabel(patient.ageYears, patient.dob)}</TableCell>
                <TableCell>{patient.sex}</TableCell>
                <TableCell>{patient.phone ?? "—"}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
        {rows.length === 0 && !patients.isFetching ? (
          <p className="px-3 py-6 text-sm text-slate-500">No patients</p>
        ) : null}
      </div>
    </section>
  );
}
