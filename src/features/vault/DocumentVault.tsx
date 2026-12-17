import { convertFileSrc } from "@tauri-apps/api/core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Card } from "@/components/ui/card";
import { PdfCanvas } from "../visit/PdfCanvas";
import {
  asIpcError,
  deleteAttachment,
  listAttachments,
  readAttachmentBytes,
  type Attachment,
  type AttachmentCategory,
} from "../../lib/ipc";
import { useShell } from "../../stores/shell";

const CATEGORIES: Array<AttachmentCategory | "ALL"> = ["ALL", "CXR", "HRCT", "PFT", "LAB", "OTHER"];

export function DocumentVault() {
  const patientId = useShell((state) => state.patientId);
  const queryClient = useQueryClient();
  const [category, setCategory] = useState<AttachmentCategory | "ALL">("ALL");
  const [leftId, setLeftId] = useState<string | null>(null);
  const [rightId, setRightId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const files = useQuery({
    queryKey: ["attachments", patientId],
    queryFn: () => listAttachments(patientId ?? ""),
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
    return <p className="p-4 text-sm text-slate-500">Open a patient first</p>;
  }

  return (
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
