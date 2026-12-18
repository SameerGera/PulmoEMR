import { getDocument, GlobalWorkerOptions } from "pdfjs-dist";
import workerSrc from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { useEffect, useRef } from "react";

GlobalWorkerOptions.workerSrc = workerSrc;

function bytesFromBase64(value: string): Uint8Array {
  const binary = atob(value);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

export function PdfCanvas({ pdfBase64 }: { pdfBase64: string }) {
  const host = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const target = host.current;
    if (!target) {
      return;
    }
    let cancelled = false;
    target.replaceChildren();
    const options: { data: Uint8Array; enableScripting: false; isEvalSupported: false } = {
      data: bytesFromBase64(pdfBase64),
      enableScripting: false,
      isEvalSupported: false,
    };
    const task = getDocument(options);
    void task.promise.then(async (pdf) => {
      for (let pageNumber = 1; pageNumber <= pdf.numPages; pageNumber += 1) {
        if (cancelled) {
          return;
        }
        const page = await pdf.getPage(pageNumber);
        const viewport = page.getViewport({ scale: 1.25 });
        const canvas = document.createElement("canvas");
        canvas.width = viewport.width;
        canvas.height = viewport.height;
        canvas.className = "mb-3 max-w-full bg-white shadow";
        const context = canvas.getContext("2d");
        if (!context) {
          return;
        }
        await page.render({ canvasContext: context, viewport }).promise;
        target.appendChild(canvas);
      }
    });
    return () => {
      cancelled = true;
      void task.destroy();
    };
  }, [pdfBase64]);

  return <div ref={host} className="min-h-0 overflow-auto rounded border border-slate-200 bg-white" />;
}
