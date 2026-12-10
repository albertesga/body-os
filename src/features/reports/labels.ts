// Texts of the reports. Every rule (status, comparison, priority) is computed in Rust
// and frozen in the snapshot; these only name the results. Same wording as the PDF.
import type { Assessed } from "../../ipc/bindings/Assessed";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { PriorityRule } from "../../ipc/bindings/PriorityRule";
import type { ReferenceId } from "../../ipc/bindings/ReferenceId";
import type { ReportStatus } from "../../ipc/bindings/ReportStatus";
import type { SeriesMeta } from "../../ipc/bindings/SeriesMeta";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { KG_PER_LB, formatNumber } from "../../shared/units";
import { SIDE_LABELS } from "../assessment/labels";
import { fmt, fmtDelta } from "../dashboard/labels";

export const STATUS_LABELS: Record<ReportStatus, string> = {
  improved: "Mejora observada",
  "possibly-not-significant": "Cambio posiblemente no significativo",
  "no-change": "Sin variación",
  worsened: "Deterioro observado",
  "neutral-change": "Cambio observado, sin valoración",
  "insufficient-data": "Sin datos suficientes",
};

export type StatusKey = "improved" | "toward" | "nsig" | "same" | "worsened" | "away" | "neutral" | "nodata";

export function statusKey(a: Assessed): StatusKey {
  switch (a.status) {
    case "improved":
      return a.toward_target ? "toward" : "improved";
    case "worsened":
      return a.toward_target ? "away" : "worsened";
    case "possibly-not-significant":
      return "nsig";
    case "no-change":
      return "same";
    case "neutral-change":
      return "neutral";
    default:
      return "nodata";
  }
}

const KEY_LABELS: Record<StatusKey, string> = {
  improved: STATUS_LABELS.improved,
  toward: "Hacia tu objetivo",
  nsig: STATUS_LABELS["possibly-not-significant"],
  same: STATUS_LABELS["no-change"],
  worsened: STATUS_LABELS.worsened,
  away: "Lejos de tu objetivo",
  neutral: STATUS_LABELS["neutral-change"],
  nodata: STATUS_LABELS["insufficient-data"],
};

export const SUMMARY_GROUPS: StatusKey[] = ["improved", "toward", "nsig", "same", "worsened", "away", "neutral", "nodata"];
export const keyLabel = (k: StatusKey) => KEY_LABELS[k];

/** Status in words, with the reliability tag where it applies (never colour alone). */
export function statusText(a: Assessed): string {
  const base = KEY_LABELS[statusKey(a)];
  return (a.status === "improved" || a.status === "worsened") && !a.reliability_known ? `${base} · sin dato de fiabilidad` : base;
}

export const STATUS_SYMBOL: Record<StatusKey, string> = {
  improved: "↑",
  toward: "→",
  nsig: "≈",
  same: "=",
  worsened: "↓",
  away: "←",
  neutral: "~",
  nodata: "–",
};

export const PRIORITY_RULES: Record<PriorityRule, string> = {
  "goal-due": "Objetivo abierto que vence en los próximos 60 días (umbral de producto)",
  "target-due": "Objetivo de métrica que vence en los próximos 60 días (umbral de producto)",
  worsened: "Deterioro observado, o lejos de tu objetivo, frente a la referencia principal",
  "section-unmeasured": "Sin ninguna medida en los últimos 3 meses (umbral de producto)",
  "missed-sessions": "Semana con sesiones planificadas sin completar",
};

const MONTHS = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
const MONTHS_SHORT = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic"];

/** "2026-11" → "noviembre de 2026"; "2026" stays. */
export function periodLabel(period: string): string {
  const [y, m] = period.split("-");
  return m ? `${MONTHS[Number(m) - 1]} de ${y}` : (y ?? period);
}

export function monthShort(period: string): string {
  const [y, m] = period.split("-");
  return m ? `${MONTHS_SHORT[Number(m) - 1]} ${y}` : period;
}

export function referenceText(r: ReferenceId, label: string): string {
  switch (r) {
    case "previous-month":
      return `Mes anterior (${monthShort(label)})`;
    case "three-months":
      return `Hace 3 meses (${monthShort(label)})`;
    case "twelve-months":
      return `Hace 1 año (${monthShort(label)})`;
    case "previous-year":
      return `Año anterior (${label})`;
    case "start-of-year":
      return "Inicio del año";
  }
}

export function seriesTitle(m: Pick<SeriesMeta, "name" | "side">): string {
  const side = SIDE_LABELS[m.side];
  return side ? `${m.name} · ${side.toLowerCase()}` : m.name;
}

const lb = (unit: DisplayUnit, wu: WeightUnit) => unit === "kg" && wu === "lb";

/** Value in the report's weight unit (kg series shown in lb when chosen). */
export function valueText(si: number | null | undefined, unit: DisplayUnit, step: number, wu: WeightUnit): string {
  if (si === null || si === undefined) return "—";
  if (lb(unit, wu)) return `${formatNumber(Math.round((si / KG_PER_LB) * 10) / 10)} lb`;
  return fmt(si, unit, step);
}

export function deltaText(si: number | null, unit: DisplayUnit, step: number, wu: WeightUnit): string {
  if (si === null) return "—";
  if (lb(unit, wu)) {
    const v = Math.round((si / KG_PER_LB) * 10) / 10;
    return `${v > 0 ? "+" : v < 0 ? "−" : "±"}${formatNumber(Math.abs(v))} lb`;
  }
  return fmtDelta(si, unit, step);
}

export const pctText = (p: number | null) => (p === null ? "—" : `${p > 0 ? "+" : p < 0 ? "−" : "±"}${Math.abs(p)} %`);

export function durationText(s: number): string {
  const h = Math.floor(s / 3600);
  const m = Math.round((s % 3600) / 60);
  return h > 0 ? `${h} h ${String(m).padStart(2, "0")} min` : `${m} min`;
}
