import { api } from "../../ipc/api";
import type { StudyToday } from "../../ipc/bindings/StudyToday";
import { useLoad } from "../../shared/useLoad";

/** `off` while Aprender is not set up: Today does not mention it. */
export type StudyDay = { kind: "loading" | "off" | "failed" } | { kind: "ready"; study: StudyToday };

async function read(): Promise<StudyDay> {
  const { status } = await api.getLearnState();
  if (status === "unavailable") return { kind: "failed" };
  return status === "ready" ? { kind: "ready", study: await api.getStudyToday() } : { kind: "off" };
}

export function useStudyDay(): StudyDay & { reload: () => void } {
  const { data, error, reload } = useLoad(read);
  return { ...(error ? { kind: "failed" as const } : (data ?? { kind: "loading" as const })), reload };
}
