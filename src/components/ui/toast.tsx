import { create } from "zustand";
import { cn } from "@/lib/utils";

type ToastTone = "ok" | "error";

type ToastItem = { id: string; message: string; tone: ToastTone };

type ToastState = {
  items: ToastItem[];
  push: (message: string, tone?: ToastTone) => void;
  dismiss: (id: string) => void;
};

export const useToast = create<ToastState>((set) => ({
  items: [],
  push: (message, tone = "ok") => {
    const id = crypto.randomUUID();
    set((state) => ({ items: [...state.items, { id, message, tone }] }));
    window.setTimeout(() => {
      set((state) => ({ items: state.items.filter((item) => item.id !== id) }));
    }, 2500);
  },
  dismiss: (id) => set((state) => ({ items: state.items.filter((item) => item.id !== id) })),
}));

export function toast(message: string, tone: ToastTone = "ok") {
  useToast.getState().push(message, tone);
}

export function Toaster() {
  const items = useToast((state) => state.items);
  return (
    <div className="pointer-events-none fixed right-3 bottom-3 z-[70] flex w-72 flex-col gap-2">
      {items.map((item) => (
        <div
          key={item.id}
          className={cn(
            "pointer-events-auto rounded-md border px-3 py-2 text-sm shadow-lg duration-200 ease-out animate-in fade-in-0 slide-in-from-bottom-2",
            item.tone === "error" ? "border-rose-200 bg-white text-rose-700" : "border-slate-200 bg-white text-slate-900",
          )}
        >
          {item.message}
        </div>
      ))}
    </div>
  );
}
