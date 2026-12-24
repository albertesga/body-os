// What today looks like, derived from the calendar. Only picks and orders entries: the
// rules (weekly minimum, patterns, next session) live in Rust.
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { CalendarView } from "../../ipc/bindings/CalendarView";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { PlannedPrescription } from "../../ipc/bindings/PlannedPrescription";
import type { PlanOverview } from "../../ipc/bindings/PlanOverview";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { addDays, dayLabel, weekStart } from "../../shared/dates";
import { zoneOf, type Zone } from "../../shared/zones";

export type TodayState =
  | { kind: "no-plan" }
  | { kind: "session"; entry: CalendarEntry; routine?: RoutineView }
  | { kind: "done"; entry: CalendarEntry; routine?: RoutineView; next?: CalendarEntry }
  | { kind: "rest"; next?: CalendarEntry; routine?: RoutineView; others: CalendarEntry[] };

export function todayState(plan: PlanOverview, calendar: CalendarView, today: string): TodayState {
  const routineOf = (e: CalendarEntry | undefined) => plan.routines.find((r) => r.routine.id === e?.routine_id);
  const entries = calendar.entries.filter((e) => e.date === today);
  const strength = entries.filter((e) => e.kind === "strength");
  const pending = strength.find((e) => e.status === "pending");
  if (pending) return { kind: "session", entry: pending, routine: routineOf(pending) };
  const next = calendar.next_session ?? undefined;
  const done = strength.find((e) => e.status === "completed");
  if (done) return { kind: "done", entry: done, routine: routineOf(done), next };
  if (plan.routines.length === 0) return { kind: "no-plan" };
  return { kind: "rest", next, routine: routineOf(next), others: entries.filter((e) => e.kind !== "strength" && e.kind !== "rest") };
}

/** Strength sessions of the week that count, by date. */
export function weekSessions(calendar: CalendarView, today: string): CalendarEntry[] {
  const from = weekStart(today);
  const to = addDays(from, 7);
  return calendar.entries
    .filter((e) => e.kind === "strength" && e.status !== "skipped" && e.date >= from && e.date < to)
    .sort((a, b) => a.date.localeCompare(b.date));
}

/** Exercises of a session: those of its day if they were changed, else those of its routine. */
export function sessionItems(entry: CalendarEntry | undefined, routine: RoutineView | undefined, calendar: CalendarView | undefined): RoutineItem[] {
  return calendar?.changed.find((c) => c.entry_id === entry?.id)?.items ?? routine?.routine.current.items ?? [];
}

/** Zone of a session: the one of its first known exercise. */
export function itemsZone(items: RoutineItem[], byId: ReadonlyMap<string, Exercise>): Zone | undefined {
  for (const i of items) {
    const e = byId.get(i.exercise_id);
    if (e) return zoneOf(e);
  }
  return undefined;
}

type Dose = Pick<PlannedPrescription, "sets" | "reps" | "duration_s">;

const range = (r: { min: number; max: number }) => (r.min === r.max ? String(r.min) : `${r.min}–${r.max}`);

/** "3 × 6–8" or "3 × 30–45 s". */
export function doseText(p: Dose): string {
  if (p.reps) return `${p.sets} × ${range(p.reps)}`;
  if (p.duration_s) return `${p.sets} × ${range(p.duration_s)} s`;
  return `${p.sets} ${p.sets === 1 ? "serie" : "series"}`;
}

/** "hoy", "mañana" or "el viernes 25". */
export function whenText(date: string, today: string): string {
  if (date === today) return "hoy";
  if (date === addDays(today, 1)) return "mañana";
  return `el ${dayLabel(date)}`;
}
