import { useCallback } from "react";
import { api } from "../../ipc/api";
import type { StudyToday } from "../../ipc/bindings/StudyToday";
import { useLoad } from "../../shared/useLoad";

/** `off` while Aprender is not set up: Today does not mention it. */
export type StudyDay = { kind: "loading" | "failed" } | { kind: "off"; adoptable: boolean } | { kind: "ready"; study: StudyToday };

async function read(): Promise<StudyDay> {
  const { status, adoptable } = await api.getLearnState();
  if (status === "unavailable") return { kind: "failed" };
  return status === "ready" ? { kind: "ready", study: await api.getStudyToday() } : { kind: "off", adoptable };
}

export function useStudyDay(today: string): StudyDay & { reload: () => void } {
  // Rust knows what day it is; it is asked again when the day changes.
  const { data, error, reload } = useLoad(useCallback(async () => ({ today, day: await read() }), [today]));
  return { ...(error ? { kind: "failed" as const } : (data?.today === today ? data.day : { kind: "loading" as const })), reload };
}
