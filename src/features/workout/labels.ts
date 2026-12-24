import type { E1rmExclusion } from "../../ipc/bindings/E1rmExclusion";
// Spanish texts and formatting for workout logging. Ids and codes come from Rust.
import type { ExerciseSummary } from "../../ipc/bindings/ExerciseSummary";
import type { Mark } from "../../ipc/bindings/Mark";
import type { PlannedPrescription } from "../../ipc/bindings/PlannedPrescription";
import type { Recommendation } from "../../ipc/bindings/Recommendation";
import type { SetValues } from "../../ipc/bindings/SetValues";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutItemOrigin } from "../../ipc/bindings/WorkoutItemOrigin";
import type { WorkoutItemStatus } from "../../ipc/bindings/WorkoutItemStatus";
import type { WorkoutStatus } from "../../ipc/bindings/WorkoutStatus";
import { formatDelta, formatDuration, formatLoad, formatNumber, incrementInUnit } from "../../shared/units";

export const PAIN_ADVICE = "Si el dolor aparece al entrenar, para. Si persiste, consulta a un profesional sanitario.";
/** Shown instead of an e1RM number (strength-estimation spec). */
export const E1RM_EXCLUSION_LABELS: Record<E1rmExclusion, string> = {
  "too-many-reps": "Más de 10 repeticiones: estimación poco fiable",
  "far-from-failure": "Lejos del fallo (RIR > 2)",
  "no-load": "Sin carga registrada",
  "no-reps": "Sin repeticiones registradas",
  "not-external-load": "No aplica: sin carga externa",
  warmup: "Solo series de calentamiento",
};
/** Repetitions left, as buttons; the last one also covers any higher RIR. */
export const EFFORT: [string, number][] = [["0", 0], ["1", 1], ["2", 2], ["3", 3], ["4 o más", 4]];

export const WITHOUT_RIR_NOTE = "sin RIR: puede infraestimar";
export const ESTIMATE_NOTE = "Estimación con la fórmula de Epley, no es un test de 1RM.";
export const SAME_EXERCISE_NOTE = "Solo se compara con el mismo ejercicio.";
export const OPTIONAL_PROGRESS = "Heurística de doble progresión. Progresar es opcional: la ACSM (2026) no la considera imprescindible para obtener beneficios.";

export const ORIGIN_LABELS: Record<WorkoutItemOrigin, string> = {
  planned: "Planificado",
  substituted: "Sustituido",
  improvised: "Improvisado",
};

export const ITEM_STATUS_LABELS: Record<WorkoutItemStatus, string> = {
  pending: "Pendiente",
  done: "Hecho",
  skipped: "Saltado",
};

export const WORKOUT_STATUS_LABELS: Record<WorkoutStatus, string> = {
  "in-progress": "En curso",
  completed: "Completado",
  cancelled: "Cancelado",
};

export function prescriptionText(p: PlannedPrescription): string {
  const amount = p.reps ? `${p.sets} × ${p.reps.min === p.reps.max ? p.reps.min : `${p.reps.min}–${p.reps.max}`}` : p.duration_s ? `${p.sets} × ${p.duration_s.min}–${p.duration_s.max} s` : `${p.sets} series`;
  return amount;
}

export function restText(s: number): string {
  return formatDuration(s);
}

/** "60 kg × 10, 10, 9" (same load) or "60 kg × 10, 62,5 kg × 8". */
export function setsText(sets: SetValues[], unit: WeightUnit): string {
  const working = sets.filter((s) => !s.is_warmup);
  if (working.length === 0) return "";
  const amount = (s: SetValues) => (s.reps !== null ? String(s.reps) : s.duration_s !== null ? `${s.duration_s} s` : "—");
  const loads = new Set(working.map((s) => s.load_kg ?? 0));
  if (loads.size === 1) {
    const load = working[0]?.load_kg ?? null;
    const prefix = load ? `${formatLoad(load, unit)} × ` : "";
    return prefix + working.map(amount).join(", ");
  }
  return working.map((s) => `${s.load_kg ? `${formatLoad(s.load_kg, unit)} × ` : ""}${amount(s)}`).join(", ");
}

/** "3×12 a RIR 2" when uniform, else "12, 11, 10". */
function doneText(sets: SetValues[]): string {
  const w = sets.filter((s) => !s.is_warmup && s.reps !== null);
  const reps = new Set(w.map((s) => s.reps));
  const rirs = new Set(w.map((s) => s.rir));
  if (reps.size === 1) {
    const rir = rirs.size === 1 ? w[0]?.rir : null;
    return `${w.length}×${w[0]?.reps ?? ""}${rir !== null && rir !== undefined ? ` a RIR ${rir}` : ""}`;
  }
  return w.map((s) => s.reps).join(", ");
}

const repsText = (n: number) => `${formatNumber(n)} ${n === 1 ? "repetición" : "repeticiones"}`;

export function markText(m: Mark | null, unit: WeightUnit): string {
  if (!m) return "—";
  switch (m.kind) {
    case "e1rm":
      return `1RM estimado ≈ ${formatLoad(m.value, unit)}`;
    case "load":
      // Bodyweight without extra load: the mark is the repetitions.
      return m.value > 0 ? `${formatLoad(m.value, unit)} × ${m.reps ?? "—"}` : repsText(m.reps ?? 0);
    case "reps":
      return repsText(m.value);
    case "duration":
      return `${formatNumber(m.value)} s`;
  }
}

export function deltaText(s: ExerciseSummary, unit: WeightUnit): string | null {
  if (s.delta === null || !s.current) return null;
  switch (s.current.kind) {
    case "e1rm":
    case "load": {
      const d = unit === "kg" ? s.delta : Math.round((s.delta / 0.45359237) * 2) / 2;
      return formatDelta(d, unit);
    }
    case "reps":
      return formatDelta(s.delta, "reps");
    case "duration":
      return formatDelta(s.delta, "s");
  }
}

export function recommendationTarget(r: Recommendation, unit: WeightUnit): string {
  const reps = r.reps_target.join(", ");
  return r.load_kg !== null && r.load_kg > 0 ? `${formatLoad(r.load_kg, unit)} × ${reps}` : `${reps} repeticiones`;
}

export function recommendationReason(r: Recommendation, sets: SetValues[], planned: PlannedPrescription, unit: WeightUnit): string {
  const inc = `${formatNumber(incrementInUnit(r.increment_kg, unit))} ${unit}`;
  const top = planned.reps?.max ?? "";
  switch (r.reason) {
    case "top-of-range-reached":
      return `Subimos ${inc} porque hiciste ${doneText(sets)}.`;
    case "below-top-of-range":
      return `${r.load_kg ? "Mantenemos la carga y buscamos" : "Buscamos"} una repetición más en las series por debajo de ${top}.`;
    case "harder-than-planned":
      return "Mantenemos la carga: alguna serie quedó 2 o más RIR por debajo del objetivo.";
    case "missing-rir":
      return "Llegaste al tope del rango, pero sin RIR registrado no sabemos cuánto te quedaba: mantenemos la carga.";
    case "pain-reported":
      return "Has registrado molestias: no subimos carga ni repeticiones. Si el dolor aparece al entrenar, para; si persiste, consulta a un profesional sanitario.";
    case "bodyweight-top-reached":
      return `Llegaste al tope (${top}) en todas las series: puedes pasar a una variante más difícil o añadir lastre.`;
    case "bodyweight-below-top":
      return "Busca una repetición más en las series por debajo del tope.";
  }
}

/** Local day [start, end) as UTC instants, for history filters. */
export function localDayStartUtc(isoDate: string): string {
  const [y = 2000, m = 1, d = 1] = isoDate.split("-").map(Number);
  return new Date(y, m - 1, d).toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function localDateTime(utc: string): string {
  const d = new Date(utc);
  return d.toLocaleString("es-ES", { weekday: "short", day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}
