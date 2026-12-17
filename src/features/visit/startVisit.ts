import { createVisit } from "../../lib/ipc";
import { queryClient } from "../../lib/queryClient";
import { useShell } from "../../stores/shell";

export async function startDraftVisit(patientId: string): Promise<void> {
  const visit = await createVisit(patientId);
  useShell.getState().showVisit(patientId, visit.id);
  void queryClient.invalidateQueries({ queryKey: ["visits", patientId] });
}
