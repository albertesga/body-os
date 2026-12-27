// In-memory fake of the padel commands. It shares the calendar entries of mockPlanState and the
// islands of mockWeekState, and mirrors the Rust rules the screens depend on.
import type { CalendarEntry } from "../ipc/bindings/CalendarEntry";
import type { MatchResult } from "../ipc/bindings/MatchResult";
import type { PadelMatch } from "../ipc/bindings/PadelMatch";
import type { PadelMatchInput } from "../ipc/bindings/PadelMatchInput";
import type { mockPlanState } from "./planFixtures";
import type { mockWeekState } from "./weekFixtures";

export type MatchSeed = Partial<PadelMatchInput> & { date: string };

/** `seed`: matches already saved, an hour and a half long without `duration_min`. */
export function mockPadelState(plan: ReturnType<typeof mockPlanState>, week: ReturnType<typeof mockWeekState>, today: string, seed: MatchSeed[] = []) {
  const saved = new Map<number, { opponents: string | null; result: MatchResult | null }>();
  const entry = (id: number) => {
    const e = plan.state.entries.find((x) => x.id === id);
    if (!e) throw { kind: "validation", field: "calendar_entry_id", message: "Ese partido ya no existe." };
    return e;
  };
  const island = (id: number) => week.state.islands.find((i) => i.calendar_entry_id === id);
  const view = (e: CalendarEntry, now: string): PadelMatch => {
    const result = saved.get(e.id)?.result ?? null;
    return {
      calendar_entry_id: e.id,
      date: e.date,
      start_min: island(e.id)?.start_min ?? null,
      duration_min: (e.planned_duration_s ?? 5400) / 60,
      opponents: saved.get(e.id)?.opponents ?? null,
      description: e.note,
      result,
      status: e.status,
      section: result ? "played" : e.status === "skipped" ? "skipped" : e.date < now || (e.date === now && e.status === "completed") ? "awaiting-result" : "upcoming",
      saved: saved.has(e.id),
    };
  };
  const resultOf = (r: PadelMatchInput["result"]): MatchResult | null => {
    if (!r) return null;
    const lead = r.sets.reduce((n, s) => n + Math.sign(s.own - s.theirs), 0);
    return { sets: r.sets, outcome: r.sets.length === 0 ? r.outcome! : lead > 0 ? "won" : lead < 0 ? "lost" : "draw" };
  };
  /** Padel without an hour added to the plan by hand, not a match yet. */
  const addPadel = (date: string, title = "Pádel"): CalendarEntry => {
    const e: CalendarEntry = {
      id: plan.state.nextId++, date, kind: "sport", routine_id: null, routine_version_id: null, title, planned_duration_s: 5400, status: "pending",
      from_pattern: false, moved_manually: true, pattern_date: null, note: null, completed_at: null,
    };
    plan.state.entries.push(e);
    return e;
  };
  const save = (input: PadelMatchInput, now: string) => {
    if (input.result && input.date > now) throw { kind: "validation", field: "result", message: "Este partido aún no se ha jugado: el resultado se añade desde su día." };
    // Padel of that day without data nor hour becomes the match.
    const free = plan.state.entries.find((x) => x.date === input.date && x.kind === "sport" && x.title === "Pádel" && x.status !== "skipped" && !saved.has(x.id) && !island(x.id));
    const e = input.calendar_entry_id === null ? (free ?? addPadel(input.date)) : entry(input.calendar_entry_id);
    const had = saved.get(e.id)?.result;
    const result = resultOf(input.result);
    Object.assign(e, { date: input.date, note: input.description, planned_duration_s: input.duration_min * 60, status: result ? "completed" : had ? "pending" : e.status });
    saved.set(e.id, { opponents: input.opponents, result });
    const own = island(e.id);
    if (input.start_min === null) week.state.islands = week.state.islands.filter((i) => i !== own);
    else if (own) Object.assign(own, { date: input.date, start_min: input.start_min, duration_min: input.duration_min });
    else
      week.state.islands.push({ id: week.state.nextId++, date: input.date, start_min: input.start_min, duration_min: input.duration_min, theme_id: 1, title: null, note: null, done: false, calendar_entry_id: e.id });
    return view(e, now);
  };
  for (const s of seed) save({ calendar_entry_id: null, start_min: null, duration_min: 90, opponents: null, description: null, result: null, ...s }, today);
  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    list_padel_matches: (a) =>
      plan.state.entries
        .filter((e) => saved.has(e.id))
        .map((e) => view(e, a.today as string))
        .sort((x, y) => x.date.localeCompare(y.date) || (x.start_min ?? -1) - (y.start_min ?? -1)),
    get_padel_match: (a) => view(entry(a.entryId as number), a.today as string),
    save_padel_match: (a) => save(a.input as PadelMatchInput, a.today as string),
    delete_padel_match: (a) => {
      const e = entry(a.entryId as number);
      saved.delete(e.id);
      plan.state.entries = plan.state.entries.filter((x) => x !== e);
      week.state.islands = week.state.islands.filter((i) => i.calendar_entry_id !== e.id);
      return null;
    },
  };
  return { saved, addPadel, handlers };
}
