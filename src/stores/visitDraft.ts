import { create } from "zustand";
import type { VisitBundle } from "../lib/ipc";

export type SaveState = "idle" | "saving" | "saved" | "error";

type VisitDraftState = {
  bundle: VisitBundle | null;
  dirty: boolean;
  revision: number;
  saveState: SaveState;
  saveMessage: string | null;
  hydrate: (bundle: VisitBundle) => void;
  edit: (recipe: (bundle: VisitBundle) => VisitBundle) => void;
  setSaveState: (saveState: SaveState, saveMessage: string | null) => void;
  clear: () => void;
};

export const useVisitDraft = create<VisitDraftState>((set) => ({
  bundle: null,
  dirty: false,
  revision: 0,
  saveState: "idle",
  saveMessage: null,
  hydrate: (bundle) => set({ bundle, dirty: false }),
  edit: (recipe) =>
    set((state) => {
      if (!state.bundle) {
        return state;
      }
      return {
        bundle: recipe(state.bundle),
        dirty: true,
        revision: state.revision + 1,
      };
    }),
  setSaveState: (saveState, saveMessage) => set({ saveState, saveMessage }),
  clear: () => set({ bundle: null, dirty: false, saveState: "idle", saveMessage: null }),
}));
