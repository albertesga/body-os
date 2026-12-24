// In-memory fake of the workout commands for UI tests. It mirrors only what the
// screens depend on (drafts vs completed sets, rest timer, close, decisions);
// the real rules and their tests live in Rust.
import type { ExerciseDetail } from "../ipc/bindings/ExerciseDetail";
import type { ExerciseSummary } from "../ipc/bindings/ExerciseSummary";
import type { HistoryFilter } from "../ipc/bindings/HistoryFilter";
import type { PlannedPrescription } from "../ipc/bindings/PlannedPrescription";
import type { RestTimerAction } from "../ipc/bindings/RestTimerAction";
import type { SetInput } from "../ipc/bindings/SetInput";
import type { SetValues } from "../ipc/bindings/SetValues";
import type { StartWorkout } from "../ipc/bindings/StartWorkout";
import type { TrainingSettings } from "../ipc/bindings/TrainingSettings";
import type { WeightUnit } from "../ipc/bindings/WeightUnit";
import type { WorkoutExercise } from "../ipc/bindings/WorkoutExercise";
import type { WorkoutRecordEdit } from "../ipc/bindings/WorkoutRecordEdit";
import type { WorkoutSession } from "../ipc/bindings/WorkoutSession";
import type { WorkoutView } from "../ipc/bindings/WorkoutView";
import { EXERCISES } from "./fixtures";

const KG_PER_LB = 0.45359237;
export const T0 = Date.parse("2026-12-08T17:00:00Z");

const rx = (sets: number, extra: Partial<PlannedPrescription> = {}): PlannedPrescription => ({
  sets,
  reps: { min: 6, max: 10 },
  duration_s: null,
  rir_target: 2,
  rest_s: 120,
  load_intent: null,
  ...extra,
});

const emptyValues = (): SetValues => ({
  load_kg: null, reps: null, duration_s: null, rir: null, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false,
});

const nameOf = (id: string) => EXERCISES.exercises.find((e) => e.id === id)?.name.es ?? id;

export type PlannedItem = { exercise_id: string; planned: PlannedPrescription };

export const ROUTINE_A: PlannedItem[] = [
  { exercise_id: "barbell-bench-press", planned: rx(2) },
  { exercise_id: "pull-up", planned: rx(2, { reps: { min: 5, max: 8 } }) },
];

export function mockWorkoutState(opts: { active?: boolean; last?: Record<string, SetValues[]>; unit?: WeightUnit } = {}) {
  const state = {
    now: T0,
    nextId: 100,
    unit: opts.unit ?? ("kg" as WeightUnit),
    session: null as WorkoutSession | null,
    closed: [] as WorkoutSession[],
    last: opts.last ?? ({} as Record<string, SetValues[]>),
    targets: {} as Record<string, { load_kg: number | null; reps_target: number[] }>,
  };
  const iso = () => new Date(state.now).toISOString();

  const newExercise = (exercise_id: string, planned: PlannedPrescription, origin: WorkoutExercise["origin"], position: number): WorkoutExercise => {
    const prefill = (state.last[exercise_id] ?? [])[0];
    return {
      id: state.nextId++,
      position,
      exercise_id,
      exercise_name: nameOf(exercise_id),
      origin,
      replaced_exercise_id: null,
      status: "pending",
      planned,
      decision: null,
      sets: Array.from({ length: planned.sets }, (_, i) => ({
        id: state.nextId++,
        set_index: i,
        values: { ...emptyValues(), load_kg: prefill?.load_kg ?? null, reps: prefill?.reps ?? null },
        rest_manual: false,
        completed_at: null,
      })),
    };
  };

  const start = (title: string, items: PlannedItem[], routine: boolean) => {
    state.session = {
      id: state.nextId++,
      calendar_entry_id: routine ? 1 : null,
      routine_id: routine ? 1 : null,
      routine_version_id: routine ? 3 : null,
      routine_version: routine ? 2 : null,
      title,
      planned_duration_s: routine ? 3600 : null,
      status: "in-progress",
      started_at: iso(),
      ended_at: null,
      duration_s: null,
      note: null,
      rest_timer_set_id: null,
      rest_adjust_s: 0,
      edited_at: null,
      exercises: items.map((it, i) => newExercise(it.exercise_id, it.planned, "planned", i)),
    };
  };
  if (opts.active) start("Workout A", ROUTINE_A, true);

  const summary = (e: WorkoutExercise): ExerciseSummary | null => {
    const done = e.sets.filter((s) => s.completed_at !== null && !s.values.is_warmup).map((s) => s.values);
    if (done.length === 0) return null;
    const best = done.reduce((a, b) => ((b.load_kg ?? 0) > (a.load_kg ?? 0) ? b : a));
    const prev = (state.last[e.exercise_id] ?? [])[0];
    const max = e.planned.reps?.max ?? 0;
    const top = done.length >= e.planned.sets && done.every((s) => (s.reps ?? 0) >= max);
    // Like Rust: the pain noted on a set left undone counts too.
    const pain = e.sets.some((s) => (s.values.pain ?? 0) > 0);
    const load = best.load_kg ?? 0;
    return {
      exercise_id: e.exercise_id,
      previous_best: prev?.load_kg != null ? { kind: "load", value: prev.load_kg, reps: prev.reps, without_rir: false, e1rm_excluded: null } : null,
      current: { kind: "load", value: load, reps: best.reps, without_rir: false, e1rm_excluded: (best.reps ?? 0) + (best.rir ?? 0) > 10 ? "too-many-reps" : null },
      delta: prev?.load_kg != null ? load - prev.load_kg : null,
      recommendation: e.planned.reps
        ? {
            action: top && !pain ? "increase" : "hold",
            reason: pain ? "pain-reported" : top ? "top-of-range-reached" : "below-top-of-range",
            load_kg: top && !pain ? load + 2.5 : load,
            reps_target: Array.from({ length: e.planned.sets }, () => (top ? e.planned.reps!.min : max)),
            increment_kg: 2.5,
          }
        : null,
      pain_reported: pain,
    };
  };

  const view = (s: WorkoutSession): WorkoutView => {
    const timerSet = s.exercises.flatMap((e) => e.sets.map((x) => ({ e, x }))).find(({ x }) => x.id === s.rest_timer_set_id);
    return {
      session: structuredClone(s),
      unit: state.unit,
      completed_sets: s.exercises.reduce((n, e) => n + e.sets.filter((x) => x.completed_at !== null).length, 0),
      planned_sets: s.exercises.filter((e) => e.status !== "skipped").reduce((n, e) => n + Math.max(e.planned.sets, e.sets.length), 0),
      rest_timer:
        timerSet && s.status === "in-progress"
          ? { set_id: timerSet.x.id, workout_exercise_id: timerSet.e.id, started_at: timerSet.x.completed_at!, duration_s: timerSet.e.planned.rest_s + s.rest_adjust_s }
          : null,
      details: s.exercises.map(
        (e): ExerciseDetail => ({
          workout_exercise_id: e.id,
          available: true,
          external_load: e.exercise_id !== "pull-up",
          increment_kg: 2.5,
          last_sets: state.last[e.exercise_id] ?? [],
          last_started_at: state.last[e.exercise_id] ? "2026-12-04T17:00:00Z" : null,
          target: state.targets[e.exercise_id] ? { exercise_id: e.exercise_id, ...state.targets[e.exercise_id]!, updated_at: iso() } : null,
          summary: summary(e),
        }),
      ),
    };
  };

  const open = () => {
    if (!state.session) throw { kind: "not_found", message: "No hay ningún entrenamiento en curso." };
    return state.session;
  };
  const findSet = (id: number) => {
    for (const e of open().exercises) for (const x of e.sets) if (x.id === id) return { e, x };
    throw { kind: "not_found", message: "Serie no encontrada." };
  };
  const toValues = (input: SetInput): SetValues => {
    const load_kg = input.load === null ? null : Math.round((input.unit === "lb" ? input.load * KG_PER_LB : input.load) * 1000) / 1000;
    if (input.reps !== null && (input.reps < 0 || input.reps > 100)) throw { kind: "validation", field: "reps", message: "Las repeticiones deben estar entre 0 y 100." };
    if (input.rir !== null && (input.rir < 0 || input.rir > 10)) throw { kind: "validation", field: "rir", message: "El RIR debe estar entre 0 y 10." };
    return {
      load_kg, reps: input.reps, duration_s: input.duration_s, rir: input.rir, rpe: input.rpe,
      rest_s: input.rest_s, pain: input.pain, note: input.note, is_warmup: input.is_warmup,
    };
  };
  const close = (status: WorkoutSession["status"]) => {
    const s = open();
    for (const e of s.exercises) e.sets = e.sets.filter((x) => x.completed_at !== null);
    s.exercises = s.exercises.filter((e) => e.sets.length > 0 || status === "completed");
    s.status = status;
    s.ended_at = iso();
    s.duration_s = Math.round((state.now - Date.parse(s.started_at)) / 1000);
    s.rest_timer_set_id = null;
    state.closed.unshift(s);
    state.session = null;
    return s.id;
  };

  const settings = (): TrainingSettings => ({ weight_unit: state.unit, equipment_increments: [{ equipment: "barbell", increment_kg: 2.5 }, { equipment: "dumbbell", increment_kg: 2 }], exercise_increments: [] });

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    get_active_workout: () => (state.session ? view(state.session) : null),
    get_workout: (a) => {
      const s = state.session?.id === a.id ? state.session : state.closed.find((x) => x.id === a.id);
      if (!s) throw { kind: "not_found", message: "Entrenamiento no encontrado." };
      return view(s);
    },
    start_workout: (a) => {
      if (state.session) throw { kind: "validation", field: "id", message: "Ya hay un entrenamiento en curso." };
      const input = a.input as StartWorkout;
      if (input.type === "free") start("Entrenamiento libre", [], false);
      else start("Workout A", ROUTINE_A, true);
      return view(state.session!);
    },
    save_workout_set: (a) => {
      const { x } = findSet(a.setId as number);
      x.values = toValues(a.input as SetInput);
      return view(open());
    },
    complete_workout_set: (a) => {
      const { e, x } = findSet(a.setId as number);
      const values = toValues(a.input as SetInput);
      if (values.reps === null && values.duration_s === null) throw { kind: "validation", field: "reps", message: "Indica las repeticiones o la duración." };
      // Like Rust's carry_over: the drafts nobody touched take these values.
      const same = (a: SetValues, b: SetValues | undefined) => !!b && a.load_kg === b.load_kg && a.reps === b.reps && a.duration_s === b.duration_s;
      const known = [emptyValues(), ...(state.last[e.exercise_id] ?? []), ...e.sets.filter((y) => y.completed_at !== null).map((y) => y.values)];
      if (!state.targets[e.exercise_id] && !values.is_warmup)
        for (const y of e.sets.slice(e.sets.indexOf(x) + 1))
          if (y.completed_at === null && known.some((k) => same(y.values, k))) y.values = { ...y.values, load_kg: values.load_kg, reps: values.reps, duration_s: values.duration_s };
      x.values = values;
      x.completed_at = iso();
      const s = open();
      s.rest_timer_set_id = x.id;
      s.rest_adjust_s = 0;
      if (e.sets.every((y) => y.completed_at !== null)) e.status = "done";
      return view(s);
    },
    delete_workout_set: (a) => {
      const { e, x } = findSet(a.setId as number);
      if (x.completed_at !== null) throw { kind: "validation", field: "id", message: "Una serie completada no se puede eliminar." };
      e.sets = e.sets.filter((y) => y.id !== x.id);
      return view(open());
    },
    add_workout_set: (a) => {
      const e = open().exercises.find((y) => y.id === a.workoutExerciseId)!;
      const prev = e.sets.at(-1)?.values ?? emptyValues();
      e.sets.push({ id: state.nextId++, set_index: e.sets.length, values: { ...prev, rest_s: null, pain: null, note: null }, rest_manual: false, completed_at: null });
      e.status = "pending";
      return view(open());
    },
    skip_workout_exercise: (a) => {
      const e = open().exercises.find((y) => y.id === a.workoutExerciseId)!;
      e.status = a.skipped ? "skipped" : "pending";
      return view(open());
    },
    substitute_workout_exercise: (a) => {
      const e = open().exercises.find((y) => y.id === a.workoutExerciseId)!;
      if (e.sets.some((x) => x.completed_at !== null)) throw { kind: "validation", field: "id", message: "Ya hay series completadas." };
      e.replaced_exercise_id = e.exercise_id;
      e.exercise_id = a.exerciseId as string;
      e.exercise_name = nameOf(e.exercise_id);
      e.origin = "substituted";
      return view(open());
    },
    add_workout_exercise: (a) => {
      const s = open();
      s.exercises.push(newExercise(a.exerciseId as string, rx(3, { rir_target: null, rest_s: 90 }), "improvised", s.exercises.length));
      return view(s);
    },
    reorder_workout_exercises: (a) => {
      const s = open();
      const order = a.order as number[];
      s.exercises = order.map((id, i) => ({ ...s.exercises.find((e) => e.id === id)!, position: i }));
      return view(s);
    },
    control_rest_timer: (a) => {
      const s = open();
      const action = a.action as RestTimerAction;
      if (action.type === "skip") s.rest_timer_set_id = null;
      else s.rest_adjust_s += action.steps * 15;
      return view(s);
    },
    set_workout_note: (a) => {
      open().note = a.note as string | null;
      return view(open());
    },
    finish_workout: (a) => {
      const s = open();
      const pending = s.exercises.filter((e) => e.status !== "skipped").reduce((n, e) => n + e.sets.filter((x) => x.completed_at === null).length, 0);
      if (pending > 0 && !a.confirmed) return { finished: false, needs_confirmation: true, pending_sets: pending, session_id: s.id };
      return { finished: true, needs_confirmation: false, pending_sets: 0, session_id: close("completed") };
    },
    cancel_workout: () => close("cancelled"),
    decide_progression: (a) => {
      const e = open().exercises.find((y) => y.id === a.workoutExerciseId)!;
      const load = a.load as number | null;
      const load_kg = load === null ? null : a.unit === "lb" ? load * KG_PER_LB : load;
      e.decision = { decision: a.decision as "accepted" | "rejected", load_kg, reps_target: a.repsTarget as number[], decided_at: iso() };
      if (a.decision === "accepted") state.targets[e.exercise_id] = { load_kg, reps_target: a.repsTarget as number[] };
      else delete state.targets[e.exercise_id];
      return view(open());
    },
    update_workout_record: (a) => {
      const s = state.closed.find((x) => x.id === a.id);
      if (!s) throw { kind: "not_found", message: "El entrenamiento no existe." };
      const edit = a.edit as WorkoutRecordEdit;
      const exercises = edit.exercises.map((ee, ei) => {
        const e = s.exercises.find((x) => x.id === ee.workout_exercise_id)!;
        const sets = ee.sets.map((se, si) => {
          let values: SetValues;
          try {
            values = toValues(se.input);
          } catch (err) {
            const f = err as { field: string; message: string };
            throw { kind: "validation", field: `exercises.${ei}.sets.${si}.${f.field}`, message: f.message };
          }
          return { id: se.id ?? state.nextId++, set_index: si, values, rest_manual: false, completed_at: edit.started_at };
        });
        return { ...e, sets, status: sets.length > 0 ? ("done" as const) : ("skipped" as const) };
      });
      s.exercises = exercises;
      s.started_at = edit.started_at;
      s.duration_s = edit.duration_s;
      s.ended_at = new Date(Date.parse(edit.started_at) + edit.duration_s * 1000).toISOString();
      s.note = edit.note;
      s.edited_at = iso();
      return view(s);
    },
    delete_workout_record: (a) => {
      const i = state.closed.findIndex((x) => x.id === a.id);
      if (i < 0) throw { kind: "not_found", message: "El entrenamiento no existe." };
      state.closed.splice(i, 1);
      return null;
    },
    list_workout_history: (a) => {
      const f = a.filter as HistoryFilter;
      const items = state.closed
        .filter((s) => !f.exercise_id || s.exercises.some((e) => e.exercise_id === f.exercise_id))
        .map((s) => ({
          id: s.id, title: s.title, routine_version: s.routine_version, status: s.status, started_at: s.started_at, ended_at: s.ended_at, duration_s: s.duration_s,
          completed_sets: s.exercises.reduce((n, e) => n + e.sets.length, 0),
          exercises: s.exercises.filter((e) => e.sets.length > 0).map((e) => e.exercise_name),
          edited_at: s.edited_at,
        }));
      return { items: items.slice(f.offset, f.offset + f.limit), total: items.length };
    },
    get_exercise_progress: (a) => ({
      exercise_id: a.exerciseId,
      external_load: true,
      increment_kg: 2.5,
      enough_for_trend: true,
      metric_version: 1,
      points: [
        ["2026-11-20T17:00:00Z", 60, 8, 74],
        ["2026-11-27T17:00:00Z", 62.5, 8, 77.5],
        ["2026-12-04T17:00:00Z", 65, 7, 80],
        ["2026-12-08T17:00:00Z", 50, 15, null],
      ].map(([at, load, reps, e1rm], i) => ({
        session_id: i + 1, started_at: at as string, e1rm_kg: e1rm as number | null, e1rm_without_rir: false,
        e1rm_excluded: e1rm === null ? ("too-many-reps" as const) : null, best_load_kg: load as number, best_load_reps: reps as number,
        max_reps: reps, max_duration_s: null, total_reps: (reps as number) * 3, working_sets: 3,
      })),
    }),
    compare_exercise_periods: (a) => ({
      exercise_id: a.exerciseId,
      external_load: true,
      first: { sessions: 1, best_e1rm_kg: 74, best_load_by_reps: [{ reps: 8, load_kg: 60 }], max_reps: 8, total_reps: 24, tonnage_kg: 1440 },
      second: { sessions: 2, best_e1rm_kg: 80, best_load_by_reps: [{ reps: 7, load_kg: 65 }, { reps: 8, load_kg: 62.5 }], max_reps: 8, total_reps: 45, tonnage_kg: 2865 },
      e1rm_delta_kg: 6,
      max_reps_delta: 0,
      conclusive: false,
      metric_version: 1,
    }),
    get_training_settings: () => settings(),
    save_training_settings: (a) => {
      const s = a.settings as TrainingSettings;
      if (s.equipment_increments.some((i) => !(i.increment_kg > 0 && i.increment_kg <= 20)))
        throw { kind: "validation", field: "increment_kg", message: "El incremento debe estar entre 0 y 20 kg." };
      state.unit = s.weight_unit;
      return settings();
    },
  };
  return { state, handlers };
}
