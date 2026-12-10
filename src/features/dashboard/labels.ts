// Texts of the performance dashboard. Every rule (classification, trend, progress) is
// computed in Rust; these only name the results. No score, no ranking, no verdicts
// beyond what the data supports.
import type { Activity } from "../../ipc/bindings/Activity";
import type { ChangeClass } from "../../ipc/bindings/ChangeClass";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import type { PeriodKind } from "../../ipc/bindings/PeriodKind";
import type { StrengthTrend } from "../../ipc/bindings/StrengthTrend";
import type { TargetState } from "../../ipc/bindings/TargetState";
import type { TrendReason } from "../../ipc/bindings/TrendReason";
import { formatNumber } from "../../shared/units";
import { SIDE_LABELS, UNIT_LABELS, formatDay, toUnit } from "../assessment/labels";

export const PERIODS: { id: PeriodKind; label: string }[] = [
  { id: "one-month", label: "1 mes" },
  { id: "three-months", label: "3 meses" },
  { id: "six-months", label: "6 meses" },
  { id: "one-year", label: "1 año" },
  { id: "all", label: "Todo" },
];

export const ACTIVITY_LABELS: Record<Activity, string> = {
  unselected: "Sin seleccionar",
  "selected-untrained": "Seleccionado, no entrenado",
  trained: "Entrenado",
  assessed: "Evaluado",
};

export const TREND_LABELS: Record<StrengthTrend, string> = {
  improving: "En mejora",
  stalled: "Estancado",
  insufficient: "Sin datos suficientes",
};

export const TREND_HINTS: Record<StrengthTrend, string> = {
  improving:
    "La mejor de las 3 últimas sesiones del ejercicio de referencia supera a la mejor anterior del periodo (1RM estimado), sin saber si supera la variabilidad normal.",
  stalled:
    "La mejor de las 3 últimas sesiones del ejercicio de referencia no supera a la mejor anterior del periodo (1RM estimado); puede estar igual o por debajo.",
  insufficient: "Hacen falta 4 sesiones con 1RM estimado del ejercicio de referencia en el periodo.",
};

export const TREND_REASON_LABELS: Record<TrendReason, string> = {
  "no-reference": "sin ejercicio de referencia",
  "not-external-load": "el ejercicio de referencia no tiene carga externa",
  "few-sessions": "menos de 4 sesiones con 1RM estimado",
};

export const CLASS_LABELS: Record<ChangeClass, string> = {
  improved: "Ha mejorado",
  maintained: "Se ha mantenido",
  worsened: "Ha empeorado",
  "neutral-change": "Cambio sin sentido de mejora",
  "insufficient-data": "Sin datos suficientes",
  "not-measured": "Falta por medir",
};

export const TARGET_STATE_LABELS: Record<TargetState, string> = {
  reached: "Alcanzado",
  near: "Cerca",
  "in-progress": "En curso",
  "below-baseline": "Más lejos que el punto de partida",
  "no-baseline": "Sin punto de partida",
  "no-current": "Sin valor actual",
};

export const RELIABILITY_UNKNOWN = "sin dato de fiabilidad: no se sabe si supera el error";
export const VERDICT_SHORT = {
  within: "dentro del error de medición",
  beyond: "supera el error de medición",
  unknown: RELIABILITY_UNKNOWN,
} as const;

export const MAP_LEGEND_NOTE = "Estado de tus datos, no tamaño ni activación muscular.";

/** Decimals of a step such as 2.5 (1), 1.25 (2) or 1 (0). */
function stepDecimals(step: number): number {
  for (let d = 0; d <= 3; d++) if (Math.abs(Math.round(step * 10 ** d) - step * 10 ** d) < 1e-9) return d;
  return 3;
}

/** Digits shown per unit (Rust already rounds to the same precision). `stepSi` is
 * the card's display step: the load increment for e1RM. */
function digits(unit: DisplayUnit, stepSi?: number): number {
  if (unit === "kg" && stepSi !== undefined && stepSi > 0) return stepDecimals(stepSi);
  switch (unit) {
    case "s":
    case "m":
      return 2;
    case "kg":
    case "cm":
    case "ml-kg-min":
      return 1;
    default:
      return 0;
  }
}

const round = (v: number, d: number) => Math.round(v * 10 ** d) / 10 ** d;

export function fmt(si: number | null | undefined, unit: DisplayUnit, stepSi?: number): string {
  if (si === null || si === undefined) return "—";
  return `${formatNumber(round(toUnit(si, unit), digits(unit, stepSi)))} ${UNIT_LABELS[unit]}`;
}

export function fmtDelta(si: number, unit: DisplayUnit, stepSi?: number): string {
  const v = round(toUnit(si, unit), digits(unit, stepSi));
  const sign = v > 0 ? "+" : v < 0 ? "−" : "±";
  return `${sign}${formatNumber(Math.abs(v))} ${UNIT_LABELS[unit]}`;
}

export const fmtPct = (pct: number) => `${pct > 0 ? "+" : pct < 0 ? "−" : "±"}${Math.abs(pct)} %`;

export const fmtDay = formatDay;

export function cardTitle(c: MetricCard): string {
  const side = SIDE_LABELS[c.side];
  return side ? `${c.name} · ${side.toLowerCase()}` : c.name;
}

export const isTraining = (c: MetricCard) => c.source === "training";

/** Neutral metrics (weight, waist, resting HR) only get a direction from a target:
 * they say "towards your target", never that the body got better or worse. */
export function classLabel(c: Pick<MetricCard, "classification" | "direction">): string {
  if (c.direction === "neutral" && c.classification === "improved") return "Hacia tu objetivo";
  if (c.direction === "neutral" && c.classification === "worsened") return "Lejos de tu objetivo";
  return CLASS_LABELS[c.classification];
}

export function periodText(from: string | null, to: string): string {
  return from ? `${fmtDay(from)} – ${fmtDay(to)}` : `Todo el histórico hasta ${fmtDay(to)}`;
}
