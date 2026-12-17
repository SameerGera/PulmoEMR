import {
  asIpcError,
  getVisit,
  saveVisitDraft,
  type SaveVisitDraft,
  type VisitBundle,
} from "../../lib/ipc";
import { queryClient } from "../../lib/queryClient";
import { useVisitDraft, type SaveState } from "../../stores/visitDraft";
import { flushVisitWrite, scheduleVisitWrite } from "./writeQueue";

function whole(value: number | null): number | null {
  if (value === null || !Number.isFinite(value)) {
    return null;
  }
  return Math.trunc(value);
}

function toDraft(bundle: VisitBundle): SaveVisitDraft {
  return {
    id: bundle.visit.id,
    chiefComplaints: bundle.visit.chiefComplaints,
    generalExamText: bundle.visit.generalExamText,
    respiratoryExam: bundle.visit.respiratoryExam,
    diagnoses: bundle.visit.diagnoses,
    labOrders: bundle.visit.labOrders,
    adviceText: bundle.visit.adviceText,
    followUpDate: bundle.visit.followUpDate,
    followUpNotes: bundle.visit.followUpNotes,
    vitals: {
      ...bundle.vitals,
      bpSystolic: whole(bundle.vitals.bpSystolic),
      bpDiastolic: whole(bundle.vitals.bpDiastolic),
      pulseBpm: whole(bundle.vitals.pulseBpm),
      rbsMgdl: whole(bundle.vitals.rbsMgdl),
      spo2Pct: whole(bundle.vitals.spo2Pct),
      respRate: whole(bundle.vitals.respRate),
      pefrLpm: whole(bundle.vitals.pefrLpm),
      mmrcGrade: whole(bundle.vitals.mmrcGrade),
      actOrCatScore: whole(bundle.vitals.actOrCatScore),
    },
    spirometry: bundle.spirometry,
    items: bundle.items.map((item, index) => ({
      ...item,
      sortOrder: index,
      isTapered: item.taperSteps.length > 0,
      taperSteps: item.taperSteps.map((step, stepIndex) => ({
        doseText: step.doseText,
        durationDays: step.durationDays,
        stepOrder: stepIndex + 1,
      })),
    })),
  };
}

async function persistCaptured(bundle: VisitBundle, revision: number): Promise<void> {
  const draft = toDraft(bundle);
  useVisitDraft.getState().setSaveState("saving", null);
  try {
    const saved = await saveVisitDraft(draft);
    const now = useVisitDraft.getState();
    if (now.bundle?.visit.id === bundle.visit.id && now.revision === revision) {
      now.hydrate(saved);
      now.setSaveState("saved", null);
    }
    queryClient.setQueryData(["visit", saved.visit.id], saved);
    void queryClient.invalidateQueries({ queryKey: ["visits", saved.visit.patientId] });
  } catch (error) {
    const ipc = asIpcError(error);
    if (ipc.code === "visitFinalized") {
      const fresh = await getVisit(bundle.visit.id);
      const current = useVisitDraft.getState();
      if (current.bundle?.visit.id === fresh.visit.id) {
        current.hydrate(fresh);
        current.setSaveState("error", ipc.message);
      }
      return;
    }
    const current = useVisitDraft.getState();
    if (current.bundle?.visit.id === bundle.visit.id) {
      current.setSaveState("error", ipc.message);
    }
    throw error;
  }
}

function capture(): { bundle: VisitBundle; revision: number } | null {
  const state = useVisitDraft.getState();
  if (!state.dirty || !state.bundle) {
    return null;
  }
  return { bundle: state.bundle, revision: state.revision };
}

export function schedulePersist(): void {
  scheduleVisitWrite(async () => {
    const captured = capture();
    if (!captured) {
      return;
    }
    await persistCaptured(captured.bundle, captured.revision);
  });
}

export async function flushPersist(): Promise<void> {
  const sealed = capture();
  await flushVisitWrite(async () => {
    const live = capture();
    const chosen =
      live && sealed && live.bundle.visit.id === sealed.bundle.visit.id && live.revision >= sealed.revision
        ? live
        : (live ?? sealed);
    if (!chosen) {
      return;
    }
    await persistCaptured(chosen.bundle, chosen.revision);
  });
  const extra = capture();
  if (extra && (!sealed || extra.revision !== sealed.revision)) {
    await flushVisitWrite(async () => {
      const again = capture() ?? extra;
      await persistCaptured(again.bundle, again.revision);
    });
  }
}

export function adoptBundle(bundle: VisitBundle, saveState: SaveState = "saved"): void {
  const draft = useVisitDraft.getState();
  draft.hydrate(bundle);
  draft.setSaveState(saveState, null);
  queryClient.setQueryData(["visit", bundle.visit.id], bundle);
  void queryClient.invalidateQueries({ queryKey: ["visits", bundle.visit.patientId] });
}
