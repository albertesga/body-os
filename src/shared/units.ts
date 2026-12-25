// Display helpers for loads. Storage is always kg; conversion rules live in Rust
// (`body_os_domain::units`) and are mirrored here only to format values.
import type { WeightUnit } from "../ipc/bindings/WeightUnit";

export const KG_PER_LB = 0.45359237;

const step = (unit: WeightUnit) => (unit === "kg" ? 0.25 : 0.5);

/** Stored kg → value in `unit`, rounded to its display step (0.25 kg or 0.5 lb). */
export function toDisplay(kg: number, unit: WeightUnit): number {
  const v = unit === "kg" ? kg : kg / KG_PER_LB;
  const s = step(unit);
  return Math.round(v / s) * s;
}

/** Like `toDisplay`, but never more than the stored value. */
export function toDisplayDown(kg: number, unit: WeightUnit): number {
  const s = step(unit);
  const v = unit === "kg" ? kg : kg / KG_PER_LB;
  return Math.floor(v / s + 1e-6) * s;
}

/** Increment in kg shown in `unit` (not rounded to the step: 2.5 kg ≈ 5.5 lb). */
export function incrementInUnit(kg: number, unit: WeightUnit): number {
  return unit === "kg" ? kg : Math.round((kg / KG_PER_LB) * 2) / 2;
}

const nf = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 2 });

export function formatNumber(n: number): string {
  return nf.format(n);
}

export function formatLoad(kg: number | null | undefined, unit: WeightUnit): string {
  if (kg === null || kg === undefined) return "—";
  return `${nf.format(toDisplay(kg, unit))} ${unit}`;
}

/** Signed difference, e.g. "+7,5 kg". */
export function formatDelta(value: number, suffix: string): string {
  const sign = value > 0 ? "+" : value < 0 ? "−" : "±";
  return `${sign}${nf.format(Math.abs(value))}${suffix ? ` ${suffix}` : ""}`;
}

export function formatDuration(s: number): string {
  const m = Math.floor(s / 60);
  const r = Math.round(s % 60);
  return `${m}:${String(r).padStart(2, "0")}`;
}

/** Parses a number typed with comma or dot; empty → null; NaN → undefined. */
export function parseNumber(text: string): number | null | undefined {
  const t = text.trim().replace(",", ".");
  if (t === "") return null;
  const n = Number(t);
  return Number.isFinite(n) ? n : undefined;
}

/** What is typed plus `delta`, never below zero; text that is not a number counts as zero. */
export function bumped(text: string, delta: number): string {
  return formatNumber(Math.max(0, Math.round(((parseNumber(text) ?? 0) + delta) * 100) / 100));
}

const KB = 1024;
const rounded = (n: number) => formatNumber(Math.round(n * 10) / 10);

/** Size of a file: "3 KB", "12,5 MB", "1,2 GB". */
export function formatBytes(bytes: number): string {
  if (bytes >= KB ** 3) return `${rounded(bytes / KB ** 3)} GB`;
  if (bytes >= KB ** 2) return `${rounded(bytes / KB ** 2)} MB`;
  return `${Math.max(1, Math.round(bytes / KB))} KB`;
}
