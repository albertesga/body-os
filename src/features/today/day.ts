// The day by hour: planned meals and the session, and which one comes next.
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { TodayState } from "./session";

/** `at`: minutes from midnight; `null` for a session without an hour. */
export type DayItem = { id: string; pending: boolean } & ({ kind: "meal"; at: number; meal: PlannedMeal } | { kind: "session"; at: number | null; entry: CalendarEntry });

/** A pending meal this late is no longer what comes next. */
const LATE_MIN = 120;

/** The meals and the session of today in order. A session without an hour goes first. */
export function dayItems(meals: PlannedMeal[], state: TodayState | undefined, hours: { entry_id: number; start_min: number }[]): DayItem[] {
  const items: DayItem[] = meals.map((meal) => ({ id: `meal-${meal.id}`, kind: "meal", at: meal.start_min, pending: meal.status === "planned", meal }));
  if (state?.kind === "session" || state?.kind === "done")
    items.push({ id: "session", kind: "session", at: hours.find((h) => h.entry_id === state.entry.id)?.start_min ?? null, pending: state.kind === "session", entry: state.entry });
  return items.sort((a, b) => (a.at ?? -1) - (b.at ?? -1));
}

/** First thing still to do. A session stays until it is done; a meal, up to two hours. */
export const nextUp = (items: DayItem[], nowMin: number): DayItem | undefined => items.find((i) => i.pending && (i.kind === "session" || i.at >= nowMin - LATE_MIN));
