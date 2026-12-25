import type { FocusStageState } from "../../../ipc/bindings/learn/FocusStageState";

/** The parts of a session by what is done in them. */
const PART: Record<string, string> = {
  warm_up: "Calentar",
  input: "Material nuevo",
  understanding: "Entender",
  retrieval: "Recordar",
  application: "Practicar",
  reflection: "Reflexionar",
};
export const partName = (s: { label: string } & ({ key: string } | { stage: string })) => PART["key" in s ? s.key : s.stage] ?? s.label;

export const PART_STATE: Record<FocusStageState, string> = { pending: "Sin hacer", current: "A medias", done: "Hecha", skipped: "Saltada" };

export const minutesOf = (seconds: number) => Math.floor(Math.max(0, seconds) / 60);
