import { Button } from "@/components/ui/button";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { PdfCanvas } from "./PdfCanvas";

export function PrintPreview({
  pdfBase64,
  onClose,
  onPrint,
  printing,
}: {
  pdfBase64: string;
  onClose: () => void;
  onPrint: () => void;
  printing: boolean;
}) {
  return (
    <Dialog open onOpenChange={(open) => { if (!open) onClose(); }}>
      <DialogContent className="flex h-[min(40rem,calc(100vh-2rem))] w-[min(48rem,calc(100vw-2rem))] max-w-none flex-col">
        <DialogHeader>
          <DialogTitle>Print preview</DialogTitle>
        </DialogHeader>
        <div className="flex justify-end gap-2 px-3">
          <Button type="button" size="sm" disabled={printing} onClick={onPrint}>
            Print
          </Button>
          <Button type="button" size="sm" variant="outline" onClick={onClose}>
            Close
          </Button>
        </div>
        <div className="min-h-0 flex-1 overflow-auto p-3">
          <PdfCanvas pdfBase64={pdfBase64} />
        </div>
      </DialogContent>
    </Dialog>
  );
}
