// Texts of the goals screen. Progress, level, milestones and validation come from
// Rust; these only name and format them. No points, streaks or rankings.
import type { Criterion } from "../../ipc/bindings/Criterion";
import type { Dose } from "../../ipc/bindings/Dose";
import type { GoalRemaining } from "../../ipc/bindings/GoalRemaining";
import type { Phase } from "../../ipc/bindings/Phase";
import type { ValueRange } from "../../ipc/bindings/ValueRange";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { GoalCategory } from "../../ipc/bindings/GoalCategory";
import type { GoalEvent } from "../../ipc/bindings/GoalEvent";
import type { GoalKind } from "../../ipc/bindings/GoalKind";
import type { GoalPriority } from "../../ipc/bindings/GoalPriority";
import type { GoalStatus } from "../../ipc/bindings/GoalStatus";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { SkillLevel } from "../../ipc/bindings/SkillLevel";
import type { UnmetCriterion } from "../../ipc/bindings/UnmetCriterion";
import { formatNumber } from "../../shared/units";
import { UNIT_LABELS } from "../assessment/labels";
import { fmt } from "../dashboard/labels";

export const CATEGORY_LABELS: Record<GoalCategory, string> = {
  calisthenics: "Calistenia",
  mobility: "Movilidad",
  movement: "Movimiento",
  performance: "Rendimiento",
  other: "Otros",
};

export const CATEGORY_ORDER: GoalCategory[] = ["calisthenics", "mobility", "movement", "performance", "other"];

export const KIND_LABELS: Record<GoalKind, string> = {
  skill: "Habilidad",
  performance: "Rendimiento",
  free: "Libre",
};

export const PRIORITY_LABELS: Record<GoalPriority, string> = { high: "Alta", medium: "Media", low: "Baja" };

export const STATUS_LABELS: Record<GoalStatus, string> = {
  active: "Activo",
  paused: "En pausa",
  completed: "Completado",
  abandoned: "Abandonado",
};

export const LEVEL_LABELS: Record<SkillLevel, string> = {
  beginner: "Inicial",
  intermediate: "Intermedio",
  advanced: "Avanzado",
};

export const NO_SOURCE = "Progresión orientativa, sin fuente verificada";
export const PRACTICE_NOTE = "Práctica, no cuenta para el objetivo";
export const METADATA_NOTE =
  "La foto o el vídeo se guarda tal cual solo en este equipo; puede contener metadatos como la ubicación.";

/** Units a free goal can use (SI conversion only for cm). */
export const FREE_UNITS: DisplayUnit[] = ["s", "reps", "kg", "cm", "m", "bpm", "ml-kg-min", "deg"];

/** Display value → SI (Rust validates the range again). */
export const fromUnit = (v: number, unit: DisplayUnit) => (unit === "cm" ? v / 100 : v);

export function criterionText(c: Criterion | null): string {
  if (!c) return "";
  return c.kind === "seconds" ? `${formatNumber(c.value)} s` : `${formatNumber(c.value)} reps`;
}

export function unmetText(u: UnmetCriterion): string {
  const unit = u.kind === "seconds" ? "s" : "reps";
  const got = u.achieved === null ? "sin dato" : `${formatNumber(u.achieved)} ${unit}`;
  return `${got} de ${formatNumber(u.required)} ${unit}`;
}

export function valueText(s: GoalSummary, si: number | null): string {
  if (si === null) return "—";
  if (s.goal.kind === "skill") return `etapa ${formatNumber(si)}`;
  return s.display_unit ? fmt(si, s.display_unit, s.display_step_si ?? undefined) : formatNumber(si);
}

/** "One-leg L-sit (3/6)" or the next milestone. */
export function levelText(s: GoalSummary): string | null {
  if (s.skill) {
    const p = s.skill;
    return p.level_name ? `${p.level_name} (${p.level_position}/${p.total})` : `Sin etapas logradas (0/${p.total})`;
  }
  return null;
}

export function nextText(s: GoalSummary): string | null {
  if (s.skill) return s.skill.next_name;
  if (s.next_milestone_si !== null) return valueText(s, s.next_milestone_si);
  if (s.target_si !== null && s.state !== "reached") return valueText(s, s.target_si);
  return null;
}

export function instantText(at: string): string {
  return new Date(at).toLocaleString("es-ES", { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}


function numberOrValue(raw: string | null, unit: DisplayUnit | null): string {
  if (raw === null) return "—";
  const n = Number(raw);
  if (!Number.isFinite(n) || !unit) return raw;
  return fmt(n, unit);
}

export function eventText(e: GoalEvent, unit: DisplayUnit | null): string {
  switch (e.kind) {
    case "created":
      return `Objetivo creado: ${e.label ?? ""}`;
    case "details-changed":
      return `Datos cambiados: ${e.label ?? ""}`;
    case "target-changed":
      return `Meta cambiada: ${numberOrValue(e.from, unit)} → ${numberOrValue(e.to, unit)}`;
    case "stage-reached":
      return `Etapa lograda: ${e.label ?? ""}`;
    case "stage-unreached":
      return `Etapa desmarcada: ${e.label ?? ""}`;
    case "stages-edited":
      return `Progresión editada (${e.label ?? ""})`;
    case "milestones-edited":
      return "Hitos cambiados";
    case "milestone-reached":
      return `Hito alcanzado: ${e.label ?? ""}`;
    case "status-changed":
      return `Estado: ${STATUS_LABELS[e.from as GoalStatus] ?? e.from} → ${STATUS_LABELS[e.to as GoalStatus] ?? e.to}`;
    case "attempt-recorded":
      return `Intento registrado: ${e.label ?? ""}`;
    case "attempt-deleted":
      return "Intento borrado";
    case "media-added":
      return `${e.label ?? "Archivo"} añadido`;
    case "media-removed":
      return `${e.label ?? "Archivo"} quitado`;
  }
}

export const unitLabel = (u: DisplayUnit) => UNIT_LABELS[u];

/** Display unit of the performance templates' destinations (only for typing values;
 * Rust validates against the metric itself). */
const PERF_UNITS: Record<string, DisplayUnit> = {
  "bench-press-e1rm": "kg",
  "barbell-bench-press": "kg",
  "pull-up-max-reps": "reps",
  "dead-hang": "s",
  "sprint-10m": "s",
  "countermovement-jump": "cm",
  "vo2max-lab": "ml-kg-min",
  "vo2max-wearable": "ml-kg-min",
  "grip-strength": "kg",
  "barbell-back-squat": "kg",
  "conventional-deadlift": "kg",
  "sumo-deadlift": "kg",
  "barbell-overhead-press": "kg",
  "hip-thrust-e1rm": "kg",
  "barbell-hip-thrust": "kg",
  "dip-max-reps": "reps",
  "front-plank": "s",
  "waist-circumference": "cm",
  "side-plank": "s",
  "sorensen-hold": "s",
  "standing-broad-jump": "cm",
  "sprint-20m": "s",
  "t-test": "s",
  "cooper-12min": "m",
  "knee-to-wall": "cm",
  "thoracic-rotation": "deg",
  "barbell-front-squat": "kg",
  "barbell-bent-over-row": "kg",
};

export const perfUnit = (refId: string): DisplayUnit | null => PERF_UNITS[refId] ?? null;

// --- Phases: plan and what is left (values from Rust; texts here). ---


export const ESTIMATE_NOTE = "Estimación según tu ritmo hasta ahora, no es una promesa.";
export const AFTER_DUE_NOTE = "A este ritmo llegarías después de tu fecha objetivo.";
export const NO_ESTIMATE = "Aún no hay datos para estimar";

const range = (r: ValueRange) => (r.min === r.max ? `${r.min}` : `${r.min}–${r.max}`);

/** "3–5 series × 5–15 s por lado · descanso 90 s · 3–4 días/semana". */
export function doseText(d: Dose, rir: number | null = null): string {
  const work = d.reps ? `${range(d.reps)} reps` : d.seconds ? `${range(d.seconds)} s` : "";
  const parts = [`${range(d.sets)} ${d.sets.max === 1 ? "serie" : "series"} × ${work}${d.per_side ? " por lado" : ""}`];
  if (rir !== null) parts.push(`RIR ${rir}`);
  parts.push(`descanso ${d.rest_s} s`, `${range(d.days_per_week)} ${d.days_per_week.max === 1 ? "día" : "días"}/semana`);
  return parts.join(" · ");
}

/** Phase title: the stage name, or the stretch "from → to" of a numeric goal. */
export function phaseName(p: Phase, s: GoalSummary): string {
  if (s.goal.kind === "skill") return p.name;
  const to = valueText(s, p.to_si);
  return p.from_si === null ? `Hasta ${to}` : `${valueText(s, p.from_si)} → ${to}`;
}

/** What is left in one phase. */
export function phaseLeftText(p: Phase, s: GoalSummary): string {
  if (p.state === "reached") return p.reached_at ? `Lograda ${instantText(p.reached_at)}` : "Lograda";
  if (s.goal.kind === "skill") {
    if (!p.criterion) return "Márcala al lograrla";
    const unit = p.criterion.kind === "seconds" ? "s" : "reps";
    if (p.best === null) return `Aún sin marca · objetivo ${criterionText(p.criterion)}`;
    return `Mejor ${formatNumber(p.best)} ${unit} de ${criterionText(p.criterion)} · faltan ${formatNumber(p.left ?? 0)} ${unit} (${p.pct ?? 0} %)`;
  }
  if (p.state === "pending") return "Pendiente";
  if (p.left === null) return "Sin valor actual";
  return `Faltan ${valueText(s, p.left)}${p.pct !== null ? ` (${p.pct} %)` : ""}`;
}

/** "Fase 4 de 6 · quedan 3 fases". */
export function remainingText(r: GoalRemaining): string {
  if (r.total_phases === 0) return "";
  if (r.current_phase === null) return `Todas las fases logradas (${r.total_phases})`;
  return `Fase ${r.current_phase} de ${r.total_phases} · ${r.phases_left === 1 ? "queda 1 fase" : `quedan ${r.phases_left} fases`}`;
}

export function estimateText(r: GoalRemaining): string | null {
  const e = r.estimate;
  if (e.status === "estimated" && e.weeks_left !== null) return e.weeks_left === 1 ? "Una semana aprox." : `Unas ${e.weeks_left} semanas`;
  if (e.status === "not-enough-data") return NO_ESTIMATE;
  return null;
}
