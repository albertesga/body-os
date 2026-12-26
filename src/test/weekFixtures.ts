// In-memory fake of the week planner commands. It shares the calendar entries of
// mockPlanState and mirrors the Rust rules the screen depends on.
import type { EntryChangeResult } from "../ipc/bindings/EntryChangeResult";
import type { ExternalEvent } from "../ipc/bindings/ExternalEvent";
import type { IslandInput } from "../ipc/bindings/IslandInput";
import type { PlanIsland } from "../ipc/bindings/PlanIsland";
import type { PlanTheme } from "../ipc/bindings/PlanTheme";
import type { ProposedSession } from "../ipc/bindings/ProposedSession";
import type { ThemeInput } from "../ipc/bindings/ThemeInput";
import type { WeekPlan } from "../ipc/bindings/WeekPlan";
import type { WeekProposal } from "../ipc/bindings/WeekProposal";
import { addDays, weekStart } from "../shared/dates";
import type { FoodBackend } from "./foodFixtures";
import { NO_STUDY, type LearnBackend } from "./learnFixtures";
import type { mockPlanState } from "./planFixtures";

type Plan = ReturnType<typeof mockPlanState>;
const invalid = (field: string, message: string) => ({ kind: "validation", field, message });
const theme = (id: number, key: PlanTheme["key"], name: string, color: PlanTheme["color"]): PlanTheme => ({ id, key, name, color, weekly_goal_min: null, archived: false });

/** `seed`: islands already in the week. Their defaults are one hour of "Inglés". `food`: its
 * planned meals are in the week too, and so is the study of `learn`. */
export function mockWeekState(plan: Plan, seed: (Partial<IslandInput> & { date: string; start_min: number })[] = [], food?: FoodBackend, learn?: LearnBackend) {
  const state = {
    themes: [theme(1, "body", "Cuerpo", "red"), theme(2, "food", "Comida", "green"), theme(3, "learn", "Aprender", "blue"), theme(4, "family", "Familia", "yellow")],
    islands: [] as IslandInput[],
    nextId: 1,
    external: [] as ExternalEvent[],
    externalStatus: "off" as WeekPlan["external_status"],
  };
  const add = (i: Partial<IslandInput> & { date: string; start_min: number }) => {
    const row: IslandInput = { duration_min: 60, theme_id: 3, title: "Inglés", note: null, done: false, calendar_entry_id: null, ...i, id: state.nextId++ };
    state.islands.push(row);
    return row;
  };
  seed.forEach(add);
  const entry = (id: number | null) => plan.state.entries.find((e) => e.id === id);
  // Entries deleted or moved in Plan take their island along.
  const sync = () => {
    state.islands = state.islands.filter((i) => i.calendar_entry_id === null || entry(i.calendar_entry_id));
    for (const i of state.islands) i.date = entry(i.calendar_entry_id)?.date ?? i.date;
  };
  const shown = (i: IslandInput): PlanIsland => {
    const { calendar_entry_id, ...rest } = i;
    const e = entry(calendar_entry_id);
    const session = e ? { calendar_entry_id: e.id, kind: e.kind, status: e.status, movable: e.status !== "completed" } : null;
    return { ...rest, id: i.id!, title: e?.title ?? i.title ?? "", done: e ? e.status === "completed" : i.done, session };
  };
  const week = (monday: string): WeekPlan => {
    sync();
    const inWeek = (d: string) => weekStart(d) === monday;
    const islands = state.islands.filter((i) => inWeek(i.date)).map(shown);
    const minutes = new Map<number, number>();
    for (const i of islands) if (i.session?.status !== "skipped") minutes.set(i.theme_id, (minutes.get(i.theme_id) ?? 0) + i.duration_min);
    const meals = food?.state.meals.filter((m) => inWeek(m.date)).map((m) => ({ ...m })) ?? [];
    for (const m of meals) if (m.status !== "skipped") minutes.set(2, (minutes.get(2) ?? 0) + m.duration_min);
    const study = learn?.weekStudy(monday) ?? NO_STUDY;
    for (const b of study.blocks) if (b.start_min !== null && b.status !== "skipped") minutes.set(3, (minutes.get(3) ?? 0) + b.duration_min);
    return {
      week_start: monday,
      themes: state.themes.map((t) => ({ ...t })),
      islands,
      unplaced: plan.state.entries
        .filter((e) => inWeek(e.date) && e.status === "pending" && e.kind !== "rest" && !state.islands.some((i) => i.calendar_entry_id === e.id))
        .map((e) => ({ calendar_entry_id: e.id, date: e.date, kind: e.kind, title: e.title, duration_min: (e.planned_duration_s ?? 3600) / 60, movable: true })),
      minutes: [...minutes].map(([theme_id, m]) => ({ theme_id, minutes: m })),
      meals,
      meals_status: food?.state.food.status === "ready" ? "ready" : "off",
      study,
      external: state.external.filter((e) => inWeek(e.date)),
      external_status: state.externalStatus,
    };
  };
  const propose = (monday: string): WeekProposal => {
    const w = week(monday);
    const placed: ProposedSession[] = w.unplaced.map((s) => {
      const taken = [...w.islands, ...w.meals].filter((i) => i.date === s.date);
      const start_min = [1080, 1020, 1140, 960].find((m) => !taken.some((i) => i.start_min < m + s.duration_min && m < i.start_min + i.duration_min)) ?? 480;
      return { calendar_entry_id: s.calendar_entry_id, title: s.title, date: s.date, start_min, duration_min: s.duration_min, changes_day: false };
    });
    return { placed, no_room: [] };
  };
  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    get_week: (a) => week(weekStart(a.date as string)),
    save_island: (a) => {
      const input = { ...(a.island as IslandInput) };
      if (input.start_min + input.duration_min > 1440) throw invalid("duration_min", "La isla tiene que terminar antes de medianoche.");
      if (input.calendar_entry_id === null && !input.title?.trim()) throw invalid("title", "El título debe tener entre 1 y 80 caracteres.");
      const e = entry(input.calendar_entry_id);
      if (e && e.date !== input.date) {
        const r = plan.handlers.update_calendar_entry!({ id: e.id, action: { type: "move", date: input.date }, confirmed: a.confirmed }) as EntryChangeResult;
        if (r.needs_confirmation) return { ...r, island: null };
      }
      const row = state.islands.find((i) => i.id === input.id) ?? add(input);
      Object.assign(row, input, { id: row.id });
      return { applied: true, needs_confirmation: false, message: null, island: shown(row) };
    },
    delete_island: (a) => {
      state.islands = state.islands.filter((i) => i.id !== a.id);
      return null;
    },
    propose_week: (a) => propose(weekStart(a.date as string)),
    apply_week_proposal: (a) => {
      const placed = a.placed as ProposedSession[];
      for (const p of placed) add({ date: p.date, start_min: p.start_min, duration_min: p.duration_min, theme_id: 1, title: null, calendar_entry_id: p.calendar_entry_id });
      return week(weekStart(placed[0]!.date));
    },
    copy_week: (a) => {
      const monday = weekStart(a.date as string);
      const own = state.islands.filter((i) => weekStart(i.date) === monday && i.calendar_entry_id === null);
      const fresh = own.filter((i) => !state.islands.some((o) => o.date === addDays(i.date, 7) && o.start_min === i.start_min && o.title === i.title));
      for (const i of fresh) add({ ...i, date: addDays(i.date, 7), done: false });
      return fresh.length;
    },
    save_theme: (a) => {
      const t = a.theme as ThemeInput;
      if (state.themes.some((x) => x.id !== t.id && x.name.toLowerCase() === t.name.trim().toLowerCase())) throw invalid("name", "Ya hay un tema con ese nombre.");
      const row = state.themes.find((x) => x.id === t.id) ?? theme(state.themes.length + 1, null, "", "ink");
      if (!state.themes.includes(row)) state.themes.push(row);
      Object.assign(row, { name: t.name.trim(), color: t.color, weekly_goal_min: t.weekly_goal_min });
      return { ...row };
    },
    set_theme_archived: (a) => {
      const row = state.themes.find((x) => x.id === a.id)!;
      row.archived = a.archived as boolean;
      return { ...row };
    },
    get_calendar: (a) => {
      sync();
      const view = plan.handlers.get_calendar!(a) as object;
      return { ...view, hours: state.islands.flatMap((i) => (i.calendar_entry_id === null ? [] : [{ entry_id: i.calendar_entry_id, start_min: i.start_min }])) };
    },
  };
  return { state, handlers };
}
