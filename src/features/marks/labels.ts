import type { RecordKind } from "../../ipc/bindings/RecordKind";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { formatLoad } from "../../shared/units";

/** What makes a mark the best one, always said next to it. */
export const RECORD_KIND_LABELS: Record<RecordKind, string> = { load: "Mayor peso", reps: "Más repeticiones", duration: "Más tiempo" };

type Values = { load_kg: number | null; reps: number | null; duration_s: number | null };

function seconds(s: number): string {
  const min = Math.floor(s / 60);
  if (min === 0) return `${s} s`;
  return s % 60 === 0 ? `${min} min` : `${min} min ${s % 60} s`;
}

/** "80 kg × 5", "12 reps", "5 reps con 20 kg" or "45 s". */
export function markText(kind: RecordKind, v: Values, unit: WeightUnit): string {
  const load = v.load_kg === null ? null : formatLoad(v.load_kg, unit);
  if (v.duration_s === null && kind === "load") return `${load ?? "—"} × ${v.reps ?? "—"}`;
  const done = v.duration_s !== null ? seconds(v.duration_s) : `${v.reps ?? 0} ${v.reps === 1 ? "rep" : "reps"}`;
  return load === null ? done : `${done} con ${load}`;
}

export function shortDay(iso: string): string {
  const d = new Date(iso);
  const year = d.getFullYear() === new Date().getFullYear() ? undefined : ("numeric" as const);
  return d.toLocaleDateString("es-ES", { day: "numeric", month: "short", year });
}
