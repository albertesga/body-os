// In-memory fake of the plan and calendar commands for UI tests. Mirrors the Rust
// rules that the screens depend on (versions, two-session confirmation, moves).
import type { AppError } from "../ipc/bindings/AppError";
import type { CalendarEntry } from "../ipc/bindings/CalendarEntry";
import type { EntryAction } from "../ipc/bindings/EntryAction";
import type { GeneratedPlan } from "../ipc/bindings/GeneratedPlan";
import type { NewCalendarEntry } from "../ipc/bindings/NewCalendarEntry";
import type { PatternSlot } from "../ipc/bindings/PatternSlot";
import type { PlanOverview } from "../ipc/bindings/PlanOverview";
import type { RoutineItem } from "../ipc/bindings/RoutineItem";
import type { RoutineVersion } from "../ipc/bindings/RoutineVersion";
import type { RoutineVersionInput } from "../ipc/bindings/RoutineVersionInput";
import type { RoutineView } from "../ipc/bindings/RoutineView";
import type { WeeklyVolume } from "../ipc/bindings/WeeklyVolume";
import { addDays, weekStart } from "../shared/dates";
import guidesJson from "../../data/guides/guides.json";
import type { TrainingGuides } from "../ipc/bindings/TrainingGuides";
import { CATALOG, EXERCISES, FLEXIBILITY_DOSES } from "./fixtures";

const item = (exercise_id: string, slot: RoutineItem["slot"], extra: Partial<RoutineItem> = {}): RoutineItem => ({
  exercise_id,
  slot,
  proposed: false,
  sets: 3,
  reps: { min: 6, max: 12 },
  duration_s: null,
  rir_target: 2,
  rest_s: 150,
  load_intent: "Carga que te deje en el RIR objetivo dentro del rango",
  ...extra,
});

/** Default dose by kind, like `suggest_routine_items` in Rust. */
export const suggested = (id: string): RoutineItem => {
  const e = EXERCISES.exercises.find((x) => x.id === id);
  if (e?.prescription_kind !== "mobility" && e?.prescription_kind !== "plyometric") {
    const timed = e?.prescription_kind === "isometric";
    return item(id, null, timed ? { reps: null, duration_s: { min: 20, max: 60 }, rir_target: null, rest_s: 60, load_intent: null } : {});
  }
  const timed = e.tracking.includes("duration_s");
  const jump = e.prescription_kind === "plyometric";
  return item(id, null, {
    sets: jump ? 3 : 2,
    reps: timed ? null : jump ? { min: 4, max: 8 } : { min: 6, max: 10 },
    duration_s: timed ? (jump ? { min: 15, max: 30 } : { min: 30, max: 30 }) : null,
    rir_target: null,
    rest_s: jump ? 90 : 15,
    load_intent: null,
  });
};

export const PLAN_A: RoutineItem[] = [
  item("barbell-bench-press", "horizontal-push"),
  item("pull-up", "vertical-pull"),
  item("barbell-back-squat", "knee-dominant"),
  item("lying-leg-curl", "knee-flexion", { rest_s: 90 }),
  item("standing-calf-raise", "calf", { rest_s: 90 }),
];

export const PLAN_B: RoutineItem[] = [
  item("barbell-romanian-deadlift", "hip-extension"),
  item("barbell-overhead-press", "upper-push"),
  item("one-arm-dumbbell-row", "horizontal-pull", { proposed: true }),
  item("leg-extension", "knee-extension", { rest_s: 90 }),
  item("standing-calf-raise", "calf", { rest_s: 90 }),
  item("dumbbell-lateral-raise", "shoulders-arms", { rest_s: 90 }),
  item("front-plank", "core", { reps: null, duration_s: { min: 20, max: 60 }, rir_target: null, rest_s: 60, load_intent: null }),
];

const estimate = (items: RoutineItem[]) => 300 + items.reduce((t, i) => t + i.sets * ((i.duration_s?.max ?? 40) + i.rest_s), 0);

const WEEKDAYS = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

export function mockPlanState(opts: { withPlan?: boolean; maxSessionS?: number; today?: string; previewNotes?: string[]; notes?: string[]; unused?: string[]; saveError?: AppError } = {}) {
  const today = opts.today ?? "2026-12-08";
  const state = {
    routines: [] as { id: number; kind: "a" | "b" | "extra"; variant_of: number | null; archived: boolean; versions: RoutineVersion[] }[],
    entries: [] as CalendarEntry[],
    pattern: [] as PatternSlot[],
    factor: 0.5,
    nextId: 1,
    changed: new Map<number, RoutineItem[]>(),
    maxSessionS: opts.maxSessionS ?? 5400,
  };
  const newVersion = (routineId: number, name: string, items: RoutineItem[], note: string | null): RoutineVersion => ({
    id: state.nextId++,
    routine_id: routineId,
    version: (state.routines.find((r) => r.id === routineId)?.versions.length ?? 0) + 1,
    name,
    goal: "hypertrophy",
    target_duration_s: 3600,
    note,
    created_at: "2026-12-08T09:00:00Z",
    items,
  });
  const addRoutine = (kind: "a" | "b" | "extra", name: string, items: RoutineItem[], variant_of: number | null = null) => {
    const id = state.nextId++;
    state.routines.push({ id, kind, variant_of, archived: false, versions: [] });
    state.routines.at(-1)!.versions.push(newVersion(id, name, items, null));
    return id;
  };
  const entry = (date: string, routineId: number): CalendarEntry => ({
    id: state.nextId++,
    date,
    kind: "strength",
    routine_id: routineId,
    routine_version_id: null,
    title: state.routines.find((r) => r.id === routineId)!.versions.at(-1)!.name,
    planned_duration_s: null,
    status: "pending",
    from_pattern: true,
    moved_manually: false,
    pattern_date: date,
    note: null,
    completed_at: null,
  });
  const apply = () => {
    for (const [kind, name, items] of [["a", "Workout A", PLAN_A], ["b", "Workout B", PLAN_B]] as const) {
      const r = state.routines.find((x) => x.kind === kind);
      if (r) r.archived = false;
      if (r) r.versions.push(newVersion(r.id, name, [...items], "Generada desde tu selección de ejercicios."));
      else addRoutine(kind, name, [...items]);
    }
    if (state.pattern.length === 0) {
      const [a, b] = state.routines;
      state.pattern = [
        { weekday: "monday", kind: "strength", routine_id: a!.id, title: null, duration_s: null },
        { weekday: "thursday", kind: "strength", routine_id: b!.id, title: null, duration_s: null },
      ];
      const ws = weekStart(today);
      for (let w = 0; w < 3; w++) {
        state.entries.push(entry(addDays(ws, 7 * w), a!.id), entry(addDays(ws, 7 * w + 3), b!.id));
      }
    }
  };
  if (opts.withPlan) apply();

  const overview = (): PlanOverview => ({
    goal: "hypertrophy",
    max_session_duration_s: state.maxSessionS,
    preferred_session_duration_s: 3600,
    routines: state.routines
      .filter((r) => !r.archived)
      .map((r): RoutineView => {
        const current = r.versions.at(-1)!;
        return {
          routine: { id: r.id, kind: r.kind, variant_of: r.variant_of, archived: r.archived, created_at: "t", version_count: r.versions.length, current },
          estimated_duration_s: estimate(current.items),
          exceeds_max_duration: estimate(current.items) > state.maxSessionS,
          suggestions: current.items.map((i) => ({
            sets: i.sets, reps: i.reps, duration_s: i.duration_s, rir_target: i.rir_target, rest_s: i.rest_s, load_intent: i.load_intent,
            bases: [
              { field: "sets", text: "Al menos 2 series por ejercicio (ACSM 2026)", verified: true },
              { field: "reps", text: "La ACSM 2026 no da rangos de repeticiones. Heurística de práctica profesional, sin referencia verificada", verified: false },
            ],
            notes: ["Llegar al fallo es opcional: entrenar al fallo no mejora de forma consistente fuerza, hipertrofia ni potencia (ACSM 2026; evidencia limitada para potencia)."],
          })),
          alternatives: current.items.map((i) => (i.exercise_id === "barbell-bench-press" ? ["dumbbell-bench-press", "machine-chest-press"] : [])),
          empty_slots: r.kind === "a" ? [{ slot: "accessory", reason: "Opcional: añade un ejercicio de aislamiento si quieres." }] : [],
        };
      }),
    unused_exercises: opts.unused ?? [],
    notes: opts.notes ?? [],
    archived: state.routines.filter((r) => r.archived).map((r) => ({ id: r.id, name: r.versions.at(-1)!.name })),
  });

  const strengthInWeek = (date: string, exclude: number) => {
    const ws = weekStart(date);
    return state.entries.filter((e) => e.id !== exclude && e.kind === "strength" && e.status !== "skipped" && weekStart(e.date) === ws).length;
  };
  const ask = { applied: false, needs_confirmation: true, message: "Esa semana se quedaría con menos de 2 sesiones de fuerza." };
  const ok = { applied: true, needs_confirmation: false, message: null };

  const volume = (ws: string): WeeklyVolume => {
    const sets = new Map<string, [number, number]>();
    const byId = new Map(EXERCISES.exercises.map((e) => [e.id, e]));
    const items = state.entries
      .filter((e) => e.kind === "strength" && e.status !== "skipped" && weekStart(e.date) === ws)
      .flatMap((e) => state.routines.find((r) => r.id === e.routine_id)!.versions.at(-1)!.items);
    for (const i of items) {
      for (const m of byId.get(i.exercise_id)?.muscles ?? []) {
        const c = sets.get(m.muscle_id) ?? [0, 0];
        if (m.participation === "primary") c[0] += i.sets;
        if (m.participation === "secondary") c[1] += i.sets;
        sets.set(m.muscle_id, c);
      }
    }
    const muscles = [...new Map(CATALOG.regions.map((r) => [r.muscle_id, r.group_id]))].map(([muscle_id, group_id]) => {
      const [d, ind] = sets.get(muscle_id) ?? [0, 0];
      return { muscle_id, group_id, count: { direct: d, indirect: ind, weighted: d + state.factor * ind }, inclusion: d > 0 ? ("direct" as const) : ind > 0 ? ("indirect-only" as const) : ("not-included" as const) };
    });
    const groups = CATALOG.groups.map((g) => {
      const ms = muscles.filter((m) => m.group_id === g.id);
      const d = Math.max(0, ...ms.map((m) => m.count.direct));
      const ind = Math.max(0, ...ms.map((m) => m.count.indirect));
      return { group_id: g.id, count: { direct: d, indirect: ind, weighted: d + state.factor * ind }, reference_sets: 10 };
    });
    return { week_start: ws, basis: items.length ? "scheduled" : "template", indirect_factor: state.factor, metric_version: 2, muscles, groups };
  };

  const preview = (): GeneratedPlan => ({
    goal: "hypertrophy",
    routines: [
      { kind: "a", name: "Workout A", target_duration_s: 3600, items: PLAN_A, empty_slots: [{ slot: "accessory", reason: "Opcional: añade un ejercicio de aislamiento si quieres." }], estimated_duration_s: estimate(PLAN_A) },
      { kind: "b", name: "Workout B", target_duration_s: 3600, items: PLAN_B, empty_slots: [], estimated_duration_s: estimate(PLAN_B) },
    ],
    unused_exercises: ["wrist-curl"],
    notes: opts.previewNotes ?? [],
  });

  /** The guides for a gym and an intermediate level: the first exercise of each place. */
  const guides = (): TrainingGuides => ({
    sources: guidesJson.sources,
    guides: guidesJson.guides.map((g) => ({
      ...g,
      warnings: g.id === "strength" ? [...g.warnings, "Antes de usar cargas altas, si tienes síntomas, una enfermedad o una lesión, consulta a un profesional sanitario. Plan OS no diagnostica."] : g.warnings,
      ideas: g.ideas.filter((i) => !("only_for" in i) || i.only_for !== "minors"),
      routines: g.routines.map((r) => {
        const items = r.items.map((d: { why: string; options: string[]; sets?: number; rest_s?: number }) => {
          const level = (id: string) => EXERCISES.exercises.find((e) => e.id === id)?.level;
          const base = suggested(d.options.find((id) => level(id) !== "advanced")!);
          const general = base.rir_target !== null && r.goal !== "strength" && r.goal !== "hypertrophy" ? { sets: 2, reps: { min: 8, max: 15 }, rir_target: 3 } : {};
          const heavy = r.goal === "strength" && base.reps ? { reps: { min: 3, max: 6 }, load_intent: "≥80 % 1RM" } : {};
          if ("flexibility" in r && r.flexibility) {
            const dose = FLEXIBILITY_DOSES.find((x) => x.role === EXERCISES.exercises.find((e) => e.id === base.exercise_id)?.flexibility?.role)!;
            const load = dose.role === "strength" ? "Baja en 3 segundos, con todo el recorrido que controles" : null;
            return { why: d.why, item: { ...base, sets: d.sets ?? dose.sets.min, reps: dose.reps, duration_s: dose.duration_s, rir_target: dose.rir?.max ?? null, rest_s: dose.rest_s, load_intent: load } };
          }
          return { why: d.why, item: { ...base, ...general, ...heavy, ...(d.sets ? { sets: d.sets } : {}), rest_s: d.rest_s ?? base.rest_s } };
        });
        const added = overview().routines.some((v) => v.routine.current.name === r.name);
        const sided = (id: string) => EXERCISES.exercises.find((e) => e.id === id)!.tracking.includes("side");
        const otherSide = "flexibility" in r ? items.filter((i) => sided(i.item.exercise_id)).reduce((n, { item: i }) => n + i.sets * (i.duration_s?.max ?? 40), 0) : 0;
        return { ...r, goal: r.goal as RoutineVersion["goal"], items, duration_s: estimate(items.map((i) => i.item)) + otherSide, light: false, missing: [], added };
      }),
    })),
  });

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    get_training_guides: () => guides(),
    add_guide_routine: (a) => {
      const r = guides().guides.find((g) => g.id === a.guideId)!.routines.find((x) => x.id === a.routineId)!;
      addRoutine("extra", r.name, r.items.map((i) => i.item));
      return overview();
    },
    preview_training_plan: () => preview(),
    apply_training_plan: () => {
      apply();
      return overview();
    },
    get_plan: () => overview(),
    save_routine_version: (a) => {
      const input = a.input as RoutineVersionInput;
      if (opts.saveError) throw opts.saveError;
      if (!input.name.trim()) throw { kind: "validation", field: "name", message: "El nombre es obligatorio." };
      if (input.items.some((i) => !Number.isFinite(i.sets) || i.sets < 1 || i.sets > 10)) {
        const idx = input.items.findIndex((i) => !Number.isFinite(i.sets) || i.sets < 1 || i.sets > 10);
        throw { kind: "validation", field: `items.${idx}.sets`, message: "Las series deben estar entre 1 y 10." };
      }
      const r = state.routines.find((x) => x.id === input.routine_id)!;
      r.versions.push({ ...newVersion(r.id, input.name, input.items, input.note), target_duration_s: input.target_duration_s });
      return overview();
    },
    suggest_routine_items: (a) => (a.exerciseIds as string[]).map(suggested),
    get_routine_versions: (a) => [...state.routines.find((r) => r.id === a.routineId)!.versions].reverse(),
    create_routine: (a) => {
      const input = a.input as { name: string; copy_of: number | null; as_variant: boolean; items: RoutineItem[]; target_duration_s: number | null };
      if (input.copy_of !== null) {
        const src = state.routines.find((r) => r.id === input.copy_of)!;
        addRoutine("extra", input.name, [...src.versions.at(-1)!.items], input.as_variant ? src.id : null);
      } else {
        if (!input.name.trim()) throw { kind: "validation", field: "name", message: "El nombre debe tener entre 1 y 60 caracteres." };
        if (!input.items.length) throw { kind: "validation", field: "items", message: "Una rutina necesita entre 1 y 20 ejercicios." };
        addRoutine("extra", input.name, input.items);
      }
      return overview();
    },
    set_routine_archived: (a) => {
      state.routines.find((r) => r.id === a.routineId)!.archived = a.archived as boolean;
      if (a.archived) {
        state.pattern = state.pattern.filter((p) => p.routine_id !== a.routineId);
        state.entries = state.entries.filter((e) => e.routine_id !== a.routineId || e.status !== "pending" || !e.from_pattern || e.date < (a.today as string));
      }
      return overview();
    },
    get_weekly_volume: (a) => volume(weekStart(a.weekStart as string)),
    save_plan_settings: (a) => {
      const f = a.indirectFactor as number;
      if (!(f >= 0 && f <= 1)) throw { kind: "validation", field: "indirect_factor", message: "El factor de series indirectas debe estar entre 0 y 1." };
      state.factor = f;
      return f;
    },
    get_calendar: (a) => {
      const from = a.from as string;
      const to = a.to as string;
      const entries = state.entries.filter((e) => e.date >= from && e.date < to).sort((x, y) => x.date.localeCompare(y.date) || x.id - y.id);
      const weeks = [];
      for (let w = weekStart(from); w < to; w = addDays(w, 7)) {
        const inWeek = state.entries.filter((e) => e.kind === "strength" && e.status !== "skipped" && weekStart(e.date) === w);
        weeks.push({ week_start: w, strength_planned: inWeek.length, strength_completed: inWeek.filter((e) => e.status === "completed").length, minimum: 2, below_minimum: inWeek.length < 2 });
      }
      const next = state.entries.filter((e) => e.kind === "strength" && e.status === "pending" && e.date >= (a.today as string)).sort((x, y) => x.date.localeCompare(y.date))[0] ?? null;
      return {
        entries, weeks, next_session: next, pattern: state.pattern, workouts: [],
        pattern_strength: state.pattern.filter((p) => p.kind === "strength").length,
        changed: [...state.changed].map(([entry_id, items]) => ({ entry_id, items, estimated_duration_s: estimate(items) })),
      };
    },
    save_weekly_pattern: (a) => {
      state.pattern = a.slots as PatternSlot[];
      const from = a.today as string;
      const fits = (e: CalendarEntry, p: PatternSlot, date: string) => e.pattern_date === date && e.kind === p.kind && e.routine_id === p.routine_id && (p.kind === "strength" || e.title === p.title);
      const dates = Array.from({ length: 21 }, (_, i) => addDays(weekStart(from), i)).filter((d) => d >= from);
      const slotsOn = (d: string) => state.pattern.filter((p) => WEEKDAYS.indexOf(p.weekday) === (new Date(`${d}T12:00:00Z`).getUTCDay() + 6) % 7);
      state.entries = state.entries.filter((e) => !e.from_pattern || e.moved_manually || e.status !== "pending" || e.date < from || slotsOn(e.date).some((p) => fits(e, p, e.date)));
      for (const d of dates)
        for (const p of slotsOn(d)) {
          if (state.entries.some((e) => fits(e, p, d))) continue;
          state.entries.push({ ...entry(d, p.routine_id ?? state.routines[0]!.id), kind: p.kind, routine_id: p.routine_id, planned_duration_s: p.duration_s, ...(p.title ? { title: p.title } : {}) });
        }
      return state.pattern;
    },
    save_entry_routine: (a) => {
      if (a.items) state.changed.set(a.id as number, a.items as RoutineItem[]);
      else state.changed.delete(a.id as number);
      return null;
    },
    add_calendar_entry: (a) => {
      const input = a.entry as NewCalendarEntry;
      if (input.kind !== "strength" && !input.title?.trim()) throw { kind: "validation", field: "title", message: "El título debe tener entre 1 y 80 caracteres." };
      const e: CalendarEntry = {
        id: state.nextId++, date: input.date, kind: input.kind, routine_id: input.routine_id, routine_version_id: null,
        title: input.title ?? state.routines.find((r) => r.id === input.routine_id)?.versions.at(-1)!.name ?? "Sesión", planned_duration_s: input.planned_duration_s, status: "pending",
        from_pattern: false, moved_manually: false, pattern_date: null, note: input.note, completed_at: null,
      };
      state.entries.push(e);
      return e;
    },
    update_calendar_entry: (a) => {
      const e = state.entries.find((x) => x.id === a.id)!;
      const action = a.action as EntryAction;
      const confirmed = a.confirmed as boolean;
      switch (action.type) {
        case "move":
          if (e.status === "completed") throw { kind: "validation", field: "date", message: "Una sesión completada no se puede mover." };
          if (!confirmed && e.kind === "strength" && weekStart(action.date) !== weekStart(e.date) && strengthInWeek(e.date, e.id) < 2) return ask;
          e.date = action.date;
          e.moved_manually = true;
          return ok;
        case "skip":
          if (!confirmed && e.kind === "strength" && strengthInWeek(e.date, e.id) < 2) return ask;
          e.status = "skipped";
          return ok;
        case "complete":
          e.status = "completed";
          return ok;
        case "reopen":
          e.status = "pending";
          return ok;
        case "note":
          e.note = action.note;
          return ok;
      }
    },
    delete_calendar_entry: (a) => {
      const e = state.entries.find((x) => x.id === a.id)!;
      if (!a.confirmed && e.kind === "strength" && strengthInWeek(e.date, e.id) < 2) return ask;
      state.entries = state.entries.filter((x) => x.id !== e.id);
      return ok;
    },
  };
  return { state, handlers };
}
