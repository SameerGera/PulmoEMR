import { create } from "zustand";

export type ShellView = "registry" | "patient" | "settings" | "formulary" | "rxGroups" | "templates" | "visit" | "trends" | "vault";
export type FormMode = "create" | "edit" | null;

type ShellState = {
  view: ShellView;
  patientId: string | null;
  visitId: string | null;
  paletteOpen: boolean;
  formMode: FormMode;
  openPalette: () => void;
  closePalette: () => void;
  openCreate: () => void;
  openEdit: () => void;
  closeForm: () => void;
  showRegistry: () => void;
  showSettings: () => void;
  showFormulary: () => void;
  showRxGroups: () => void;
  showTemplates: () => void;
  showPatient: (id: string) => void;
  showVisit: (patientId: string, visitId: string) => void;
  showTrends: () => void;
  showVault: () => void;
  selectPatient: (id: string) => void;
  clearPatient: () => void;
};

export const useShell = create<ShellState>((set) => ({
  view: "registry",
  patientId: null,
  visitId: null,
  paletteOpen: false,
  formMode: null,
  openPalette: () => set({ paletteOpen: true }),
  closePalette: () => set({ paletteOpen: false }),
  openCreate: () => set({ formMode: "create", paletteOpen: false }),
  openEdit: () => set({ formMode: "edit", paletteOpen: false }),
  closeForm: () => set({ formMode: null }),
  showRegistry: () => set({ view: "registry", paletteOpen: false }),
  showSettings: () => set({ view: "settings", paletteOpen: false }),
  showFormulary: () => set({ view: "formulary", paletteOpen: false }),
  showRxGroups: () => set({ view: "rxGroups", paletteOpen: false }),
  showTemplates: () => set({ view: "templates", paletteOpen: false }),
  showPatient: (id) =>
    set({
      view: "patient",
      patientId: id,
      visitId: null,
      paletteOpen: false,
      formMode: null,
    }),
  showVisit: (patientId, visitId) =>
    set({
      view: "visit",
      patientId,
      visitId,
      paletteOpen: false,
      formMode: null,
    }),
  showTrends: () => set({ view: "trends", paletteOpen: false, formMode: null }),
  showVault: () => set({ view: "vault", paletteOpen: false, formMode: null }),
  selectPatient: (id) => set({ patientId: id, visitId: null, paletteOpen: false, formMode: null }),
  clearPatient: () => set({ patientId: null, visitId: null }),
}));
