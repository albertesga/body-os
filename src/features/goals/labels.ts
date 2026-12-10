// Texts of the goals screen. Progress, level, milestones and validation come from
// Rust; these only name and format them. No points, streaks or rankings.
import type { Criterion } from "../../ipc/bindings/Criterion";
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

/** Read-only media URL of the custom protocol (macOS form). */
export const mediaUrl = (id: number) => `bodyos-media://localhost/${id}`;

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

export function sizeText(bytes: number): string {
  return bytes >= 1024 * 1024 ? `${formatNumber(Math.round((bytes / 1024 / 1024) * 10) / 10)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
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
      return `Target cambiado: ${numberOrValue(e.from, unit)} → ${numberOrValue(e.to, unit)}`;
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
};

export const perfUnit = (refId: string): DisplayUnit | null => PERF_UNITS[refId] ?? null;
