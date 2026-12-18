import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Textarea } from "@/components/ui/textarea";
import {
  asIpcError,
  deleteTemplate,
  listTemplates,
  saveTemplate,
  type TemplateType,
} from "../../lib/ipc";

type Saver = (() => void) | null;

const TYPES: TemplateType[] = ["chief_complaint", "diagnosis", "advice", "lab_panel"];

export function TemplatesScreen({ registerSaver, saveEnabled }: { registerSaver: (saver: Saver) => void; saveEnabled: boolean }) {
  const queryClient = useQueryClient();
  const [filter, setFilter] = useState<TemplateType | "">("");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [templateType, setTemplateType] = useState<TemplateType>("advice");
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const [error, setError] = useState<string | null>(null);

  const templates = useQuery({
    queryKey: ["templates", filter],
    queryFn: () => listTemplates(filter === "" ? null : filter),
  });

  useEffect(() => {
    const selected = (templates.data ?? []).find((item) => item.id === selectedId);
    if (!selected) {
      return;
    }
    setTemplateType(selected.templateType);
    setTitle(selected.title);
    setBody(selected.templateType === "lab_panel" ? (selected.payload.tests ?? []).join("\n") : (selected.payload.text ?? ""));
  }, [selectedId, templates.data]);

  const save = useMutation({
    mutationFn: () =>
      saveTemplate({
        id: selectedId,
        templateType,
        title,
        payload: templateType === "lab_panel"
          ? { tests: body.split("\n").map((line) => line.trim()).filter((line) => line.length > 0) }
          : { text: body },
      }),
    onSuccess: async (template) => {
      setSelectedId(template.id);
      setError(null);
      await queryClient.invalidateQueries({ queryKey: ["templates"] });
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
  }, [title, body, templateType, selectedId, registerSaver, saveEnabled]);

  return (
    <section className="grid min-h-0 flex-1 grid-cols-[18rem_1fr] bg-slate-50">
      <div className="flex min-h-0 flex-col border-r border-slate-200 bg-white">
        <div className="space-y-2 border-b border-slate-200 p-2">
          <select value={filter} onChange={(event) => setFilter(event.target.value as TemplateType | "")} className="w-full rounded border border-slate-300 px-2 py-1 text-sm" aria-label="Template type">
            <option value="">All types</option>
            {TYPES.map((type) => (
              <option key={type} value={type}>{type}</option>
            ))}
          </select>
          <Button
            type="button"
            size="sm"
            onClick={() => {
              setSelectedId(null);
              setTemplateType("advice");
              setTitle("");
              setBody("");
              setError(null);
            }}
          >
            New template
          </Button>
        </div>
        <ul className="min-h-0 flex-1 divide-y divide-slate-100 overflow-auto">
          {(templates.data ?? []).map((template) => (
            <li key={template.id}>
              <button type="button" onClick={() => setSelectedId(template.id)} className={`block w-full border-l-2 px-2 py-1.5 text-left text-sm transition-colors duration-150 hover:bg-slate-50 ${template.id === selectedId ? "border-l-teal-600 bg-teal-50/70" : "border-l-transparent"}`}>
                {template.title}
                <span className="block text-xs text-slate-500">{template.templateType}</span>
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
        <h1 className="text-base font-semibold">{selectedId ? "Edit template" : "New template"}</h1>
        <label className="flex flex-col gap-1">
          Type
          <select value={templateType} onChange={(event) => setTemplateType(event.target.value as TemplateType)} className="rounded border border-slate-300 px-2 py-1">
            {TYPES.map((type) => (
              <option key={type} value={type}>{type}</option>
            ))}
          </select>
        </label>
        <label className="flex flex-col gap-1">
          Title
          <Input value={title} onChange={(event) => setTitle(event.target.value)} />
        </label>
        <label className="flex flex-col gap-1">
          {templateType === "lab_panel" ? "Tests, one per line" : "Text"}
          <Textarea value={body} onChange={(event) => setBody(event.target.value)} rows={8} />
        </label>
        {error ? <p className="text-red-700">{error}</p> : null}
        <div className="flex justify-end gap-2 border-t border-slate-100 pt-3">
          <Button type="submit" className="w-auto px-6" disabled={save.isPending}>Save</Button>
          {selectedId ? (
            <button
              type="button"
              className="rounded border border-slate-300 px-3 py-1"
              onClick={() => {
                if (!window.confirm("Delete this template?")) {
                  return;
                }
                deleteTemplate(selectedId)
                  .then(async () => {
                    setSelectedId(null);
                    setTitle("");
                    setBody("");
                    await queryClient.invalidateQueries({ queryKey: ["templates"] });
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
}
