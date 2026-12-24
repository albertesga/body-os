// The day by hour: planned meals and the session, and which one comes next.
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { TodayState } from "./session";

/** `at`: minutes from midnight; `null` for a session without an hour. */
export type DayItem = { id: string; pending: boolean } & ({ kind: "meal"; at: number; meal: PlannedMeal } | { kind: "session" | "activity"; at: number | null; entry: CalendarEntry });

/** A pending meal this late is no longer what comes next. */
const LATE_MIN = 120;

/** The meals and the session of today, or its other activity, in order. What has no hour goes first. */
export function dayItems(meals: PlannedMeal[], state: TodayState | undefined, other: CalendarEntry | undefined, hours: { entry_id: number; start_min: number }[]): DayItem[] {
  const items: DayItem[] = meals.map((meal) => ({ id: `meal-${meal.id}`, kind: "meal", at: meal.start_min, pending: meal.status === "planned", meal }));
  const at = (e: CalendarEntry) => hours.find((h) => h.entry_id === e.id)?.start_min ?? null;
  if (state?.kind === "session" || state?.kind === "done") items.push({ id: "session", kind: "session", at: at(state.entry), pending: state.kind === "session", entry: state.entry });
  else if (other) items.push({ id: "activity", kind: "activity", at: at(other), pending: other.status === "pending", entry: other });
  return items.sort((a, b) => (a.at ?? -1) - (b.at ?? -1));
}

/** First thing still to do. A session stays until it is done; a meal, up to two hours. There is
 * nothing to start in another activity, like padel: it never takes the place of a meal. */
export const nextUp = (items: DayItem[], nowMin: number): DayItem | undefined =>
  items.find((i) => i.pending && (i.kind === "session" || (i.kind === "meal" && i.at >= nowMin - LATE_MIN)));
