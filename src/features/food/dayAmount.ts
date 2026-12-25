// Sums of a day for the screen. The amounts come from Rust; a missing one is never a zero.
import type { DayAmount } from "../../ipc/bindings/DayAmount";
import { roundText } from "./labels";

/** What was eaten plus what is planned; `null` when neither has the value. */
export const totalOf = (a: DayAmount) => (a.eaten === null && a.planned === null ? null : (a.eaten ?? 0) + (a.planned ?? 0));

const some = (n: number | null, partial: boolean, unit: string) => (n === null ? "sin datos" : `${partial ? "al menos " : ""}${roundText(n)} ${unit}`);
export const eatenText = (a: DayAmount, unit: string) => some(a.eaten, a.eaten_partial, unit);
export const plannedText = (a: DayAmount, unit: string) => some(a.planned, a.planned_partial, unit);
export const totalText = (a: DayAmount, unit: string) => some(totalOf(a), a.eaten_partial || a.planned_partial, unit);

/** Distance to the target, without judging it. */
export function differenceText(a: DayAmount, unit: string): string | null {
  const total = totalOf(a);
  if (total === null || a.target === null) return null;
  const d = Math.round(total) - Math.round(a.target);
  if (d === 0) return `igual que tu objetivo de ${roundText(a.target)} ${unit}`;
  return `${roundText(Math.abs(d))} ${unit} por ${d > 0 ? "encima" : "debajo"} de tu objetivo de ${roundText(a.target)} ${unit}`;
}
