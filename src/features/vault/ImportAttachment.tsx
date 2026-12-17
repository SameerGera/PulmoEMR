import { open } from "@tauri-apps/plugin-dialog";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { Button } from "@/components/ui/button";
import { asIpcError, importAttachment, type AttachmentCategory } from "../../lib/ipc";

const CATEGORIES: readonly AttachmentCategory[] = ["CXR", "HRCT", "PFT", "LAB", "OTHER"];

export function ImportAttachment({ visitId }: { visitId: string }) {
  const queryClient = useQueryClient();
  const [category, setCategory] = useState<AttachmentCategory>("CXR");
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState(false);

  async function pick() {
    setPending(true);
    try {
      const selected = await open({
        multiple: false,
        filters: [{ name: "Reports", extensions: ["png", "jpg", "jpeg", "webp", "pdf"] }],
      });
      if (typeof selected !== "string") {
        return;
      }
      await importAttachment(visitId, category, selected);
      await queryClient.invalidateQueries({ queryKey: ["attachments"] });
      setError(null);
    } catch (err) {
      setError(asIpcError(err).message);
    } finally {
      setPending(false);
    }
  }

  return (
    <div className="mb-2 flex flex-wrap items-center gap-2">
      <select className="rounded border border-slate-300 px-2 py-1 text-sm" value={category} onChange={(event) => setCategory(event.target.value as AttachmentCategory)}>
        {CATEGORIES.map((item) => (
          <option key={item} value={item}>
            {item}
          </option>
        ))}
      </select>
      <Button type="button" size="sm" variant="outline" disabled={pending} onClick={() => void pick()}>
        Import file
      </Button>
      {error ? <span className="text-sm text-red-700">{error}</span> : null}
    </div>
  );
}