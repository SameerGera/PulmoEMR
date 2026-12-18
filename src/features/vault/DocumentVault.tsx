import { convertFileSrc } from "@tauri-apps/api/core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { PdfCanvas } from "../visit/PdfCanvas";
import {
  ageLabel,
  asIpcError,
  deleteAttachment,
  getPatient,
  listAttachments,
  readAttachmentBytes,
  searchPatients,
  type Attachment,
  type AttachmentCategory,
} from "../../lib/ipc";
import { useShell } from "../../stores/shell";

const CATEGORIES: Array<AttachmentCategory | "ALL"> = ["ALL", "CXR", "HRCT", "PFT", "LAB", "OTHER"];

export function DocumentVault() {
  const patientId = useShell((state) => state.patientId);
  const selectPatient = useShell((state) => state.selectPatient);
  const clearPatient = useShell((state) => state.clearPatient);
  const queryClient = useQueryClient();
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<AttachmentCategory | "ALL">("ALL");
  const [leftId, setLeftId] = useState<string | null>(null);
  const [rightId, setRightId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const files = useQuery({
    queryKey: ["attachments", patientId],
    queryFn: () => listAttachments(patientId ?? ""),
    enabled: Boolean(patientId),
  });
  const patients = useQuery({
    queryKey: ["patients", "vault-picker", query],
    queryFn: () => searchPatients(query, query.trim() === "" ? 12 : 20),
    enabled: !patientId,
  });
  const patient = useQuery({
    queryKey: ["patient", patientId],
    queryFn: () => getPatient(patientId ?? ""),
    enabled: Boolean(patientId),
  });
  const visible = (files.data ?? []).filter((file) => category === "ALL" || file.category === category);
  const left = visible.find((file) => file.id === leftId) ?? files.data?.find((file) => file.id === leftId) ?? null;
  const right = visible.find((file) => file.id === rightId) ?? files.data?.find((file) => file.id === rightId) ?? null;

  async function remove(file: Attachment) {
    if (!window.confirm(`Delete ${file.originalFilename}?`)) {
      return;
    }
    try {
      await deleteAttachment(file.id);
      if (leftId === file.id) {
        setLeftId(null);
      }
      if (rightId === file.id) {
        setRightId(null);
      }
      await queryClient.invalidateQueries({ queryKey: ["attachments", patientId] });
      setError(null);
    } catch (err) {
      setError(asIpcError(err).message);
    }
  }

  if (!patientId) {
    return (
      <div className="flex min-h-0 flex-1 items-center justify-center bg-slate-50 p-4">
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

  return (
    <div className="flex min-h-0 flex-1 flex-col bg-slate-50">
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-200 bg-white px-3 py-2">
        <p className="text-sm text-slate-700">{patient.data ? `${patient.data.fullName} · ${patient.data.uhid}` : "Patient"}</p>
        <Button type="button" size="sm" variant="outline" onClick={() => clearPatient()}>Change patient</Button>
      </div>
    <div className="flex min-h-0 flex-1">
      <aside className="w-[280px] shrink-0 overflow-auto border-r border-slate-200 bg-white p-3">
        <label className="mb-2 block text-xs text-slate-500">
          Category
          <select className="mt-1 w-full rounded border border-slate-300 px-2 py-1 text-sm" value={category} onChange={(event) => setCategory(event.target.value as AttachmentCategory | "ALL")}>
            {CATEGORIES.map((item) => (
              <option key={item} value={item}>
                {item}
              </option>
            ))}
          </select>
        </label>
        {error ? <p className="mb-2 text-sm text-red-700">{error}</p> : null}
        {files.error ? <p className="mb-2 text-sm text-red-700">{asIpcError(files.error).message}</p> : null}
        <ul className="space-y-2">
          {visible.map((file) => (
            <li key={file.id}>
              <Card className="p-2 text-sm">
              <p className="font-medium text-slate-900">{file.originalFilename}</p>
              <p className="text-xs text-slate-500">
                {file.category} · {file.sha256.slice(0, 8)}
              </p>
              <div className="mt-1 flex gap-2">
                <button type="button" className="text-teal-800" onClick={() => setLeftId(file.id)}>
                  Left
                </button>
                <button type="button" className="text-teal-800" onClick={() => setRightId(file.id)}>
                  Right
                </button>
                <button type="button" className="text-slate-600" onClick={() => void remove(file)}>
                  Delete
                </button>
              </div>
              </Card>
            </li>
          ))}
        </ul>
        {visible.length === 0 ? <p className="text-sm text-slate-500">No documents</p> : null}
      </aside>
      <div className="grid min-w-0 flex-1 grid-cols-2 gap-2 overflow-auto p-3">
        <Pane file={left} />
        <Pane file={right} />
      </div>
    </div>
    </div>
  );
}

function Pane({ file }: { file: Attachment | null }) {
  const bytes = useQuery({
    queryKey: ["attachment-bytes", file?.id],
    queryFn: () => readAttachmentBytes(file?.id ?? ""),
    enabled: file?.mimeType === "application/pdf",
  });

  return (
    <section className="min-h-0 overflow-auto rounded border border-slate-200 bg-slate-50 p-2">
      {!file ? <p className="text-sm text-slate-500">Select a file</p> : null}
      {file && file.mimeType.startsWith("image/") ? (
        <img src={convertFileSrc(file.absolutePath)} alt={file.originalFilename} className="max-w-full" />
      ) : null}
      {file?.mimeType === "application/pdf" && bytes.data ? <PdfCanvas pdfBase64={bytes.data.dataBase64} /> : null}
      {file?.mimeType === "application/pdf" && bytes.error ? <p className="text-sm text-red-700">{asIpcError(bytes.error).message}</p> : null}
    </section>
  );
}
