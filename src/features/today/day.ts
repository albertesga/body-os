// The day by hour: planned meals, study and the session, and which one comes next.
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { TodayState } from "./session";

/** `at`: minutes from midnight; `null` for a session or some study without an hour. */
export type DayItem = { id: string; pending: boolean } & (
  | { kind: "meal"; at: number; meal: PlannedMeal }
  | { kind: "study"; at: number | null; block: StudyBlock }
  | { kind: "session" | "activity"; at: number | null; entry: CalendarEntry }
);

/** A pending meal or some study this late is no longer what comes next. */
const LATE_MIN = 120;

/** What the day has, in order. A session without an hour goes first; study without it, last. */
export function dayItems(plan: { meals: PlannedMeal[]; study: StudyBlock[]; state: TodayState | undefined; other: CalendarEntry | undefined; hours: { entry_id: number; start_min: number }[] }): DayItem[] {
  const { state, other } = plan;
  const items: DayItem[] = plan.meals.map((meal) => ({ id: `meal-${meal.id}`, kind: "meal", at: meal.start_min, pending: meal.status === "planned", meal }));
  for (const block of plan.study) items.push({ id: `study-${block.id}`, kind: "study", at: block.start_min, pending: block.status === "pending", block });
  const at = (e: CalendarEntry) => plan.hours.find((h) => h.entry_id === e.id)?.start_min ?? null;
  if (state?.kind === "session" || state?.kind === "done") items.push({ id: "session", kind: "session", at: at(state.entry), pending: state.kind === "session", entry: state.entry });
  else if (other) items.push({ id: "activity", kind: "activity", at: at(other), pending: other.status === "pending", entry: other });
  const order = (i: DayItem) => i.at ?? (i.kind === "study" ? 24 * 60 : -1);
  return items.sort((a, b) => order(a) - order(b));
}

/** First thing still to do. A session stays until it is done; a meal or some study, up to two
 * hours. There is nothing to start in another activity, like padel: it never takes their place. */
export const nextUp = (items: DayItem[], nowMin: number): DayItem | undefined =>
  items.find((i) => i.pending && i.kind !== "activity" && (i.kind === "session" || i.at === null || i.at >= nowMin - LATE_MIN));
