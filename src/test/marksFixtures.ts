// Marks in memory for tests and the preview: the same shapes as Rust, with sample workouts
// for a few exercises and whatever is written by hand on top.
import type { ExerciseMark } from "../ipc/bindings/ExerciseMark";
import type { ExerciseMarks } from "../ipc/bindings/ExerciseMarks";
import type { ExercisePoint } from "../ipc/bindings/ExercisePoint";
import type { ExerciseProgress } from "../ipc/bindings/ExerciseProgress";
import type { MarkInput } from "../ipc/bindings/MarkInput";
import type { MarkValue } from "../ipc/bindings/MarkValue";
import type { RecordKind } from "../ipc/bindings/RecordKind";
import type { Exercise } from "../ipc/bindings/Exercise";
import catalogJson from "../../data/exercises/catalog.json";
import { KG_PER_LB } from "../shared/units";

const EXERCISES = new Map((catalogJson.exercises as unknown as Exercise[]).map((e) => [e.id, e]));

export function recordKind(id: string): RecordKind {
  const e = EXERCISES.get(id);
  if (e?.tracking.includes("duration_s")) return "duration";
  return e?.load_type === "external" && e.tracking.includes("load_kg") && !e.equipment.every((o) => o.includes("band")) ? "load" : "reps";
}

type Sample = [at: string, load: number | null, amount: number, e1rm?: number | null];

export const SAMPLE_WORKOUTS: Record<string, Sample[]> = {
  "barbell-bench-press": [
    ["2026-11-20T17:00:00Z", 60, 8, 74],
    ["2026-11-27T17:00:00Z", 62.5, 8, 77.5],
    ["2026-12-04T17:00:00Z", 65, 7, 80],
    ["2026-12-08T17:00:00Z", 50, 15, null],
  ],
  "pull-up": [
    ["2026-11-20T17:00:00Z", null, 6],
    ["2026-11-27T17:00:00Z", null, 7],
    ["2026-12-04T17:00:00Z", null, 9],
  ],
};

function point(kind: RecordKind, session: number | null, at: string, load: number | null, amount: number, e1rm: number | null): ExercisePoint {
  const timed = kind === "duration";
  return {
    session_id: session,
    mark_id: session === null ? 1 : null,
    started_at: at,
    e1rm_kg: e1rm,
    e1rm_without_rir: false,
    e1rm_excluded: kind === "load" && e1rm === null ? "too-many-reps" : null,
    best_load_kg: load,
    best_load_reps: load === null || timed ? null : amount,
    max_reps: timed ? null : amount,
    max_duration_s: timed ? amount : null,
    total_reps: timed ? 0 : amount * (session === null ? 1 : 3),
    working_sets: session === null ? 1 : 3,
  };
}

export function mockMarks(o: { workouts?: Record<string, Sample[]>; marks?: ExerciseMark[] } = {}) {
  const workouts = o.workouts ?? {};
  const state = { marks: [...(o.marks ?? [])], nextId: 100 };
  const e1rm = (m: ExerciseMark) => (recordKind(m.exercise_id) === "load" && m.load_kg && (m.reps ?? 99) <= 10 ? Math.floor((m.load_kg * (1 + (m.reps === 1 ? 0 : (m.reps ?? 0) / 30))) / 2.5) * 2.5 : null);
  const progress = (id: string): ExerciseProgress => {
    const kind = recordKind(id);
    const points = [
      ...(workouts[id] ?? []).map(([at, load, amount, est], i) => point(kind, i + 1, at, load, amount, est ?? null)),
      ...state.marks.filter((m) => m.exercise_id === id).map((m) => point(kind, null, m.performed_at, m.load_kg, m.reps ?? m.duration_s ?? 0, e1rm(m))),
    ].sort((a, b) => a.started_at.localeCompare(b.started_at));
    return { exercise_id: id, external_load: kind === "load", kind, increment_kg: 2.5, points, enough_for_trend: points.length >= 3, metric_version: 1 };
  };
  const summary = (id: string): ExerciseMarks[] => {
    const kind = recordKind(id);
    const { points } = progress(id);
    const last = points.at(-1);
    if (!last) return [];
    const value = (p: ExercisePoint): MarkValue => ({ performed_at: p.started_at, load_kg: p.best_load_kg, reps: p.max_reps, duration_s: p.max_duration_s });
    const size = (p: ExercisePoint) => (kind === "load" ? p.best_load_kg : kind === "reps" ? p.max_reps : p.max_duration_s) ?? 0;
    const best = points.reduce((a, b) => (size(b) > size(a) ? b : a));
    const loaded = points.filter((p) => p.best_load_kg !== null);
    const heaviest = kind === "load" || loaded.length === 0 ? undefined : loaded.reduce((a, b) => ((b.best_load_kg ?? 0) > (a.best_load_kg ?? 0) ? b : a));
    const estimates = points.flatMap((p) => p.e1rm_kg ?? []);
    return [
      {
        exercise_id: id,
        kind,
        best: value(best),
        first: best === points[0] ? null : value(points[0]!),
        heaviest: heaviest && heaviest !== best ? value(heaviest) : null,
        best_e1rm_kg: estimates.length > 0 ? Math.max(...estimates) : null,
        last_at: last.started_at,
        marks: state.marks.filter((m) => m.exercise_id === id).sort((a, b) => b.performed_at.localeCompare(a.performed_at)),
      },
    ];
  };
  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    get_exercise_progress: (a) => progress(a.exerciseId as string),
    list_exercise_marks: (a) => {
      const ids = a.exerciseId ? [a.exerciseId as string] : [...new Set([...Object.keys(workouts), ...state.marks.map((m) => m.exercise_id)])];
      return ids.flatMap(summary).sort((x, y) => y.last_at.localeCompare(x.last_at));
    },
    save_exercise_mark: (a) => {
      const i = a.input as MarkInput;
      const kind = recordKind(i.exercise_id);
      const fail = (field: string, message: string) => ({ kind: "validation", field, message });
      if (kind === "load" && !i.load) throw fail("load", "Escribe el peso.");
      if (kind === "duration" ? !i.duration_s : !i.reps) throw kind === "duration" ? fail("duration_s", "Escribe los segundos.") : fail("reps", "Escribe las repeticiones.");
      const load_kg = i.load ? (i.unit === "lb" ? i.load * KG_PER_LB : i.load) : null;
      const m: ExerciseMark = {
        id: (a.markId as number | null) ?? state.nextId++,
        exercise_id: i.exercise_id, performed_at: i.performed_at, performed_on: i.performed_on, load_kg, reps: i.reps, duration_s: i.duration_s, rir: i.rir,
      };
      state.marks = [...state.marks.filter((x) => x.id !== m.id), m];
      return m;
    },
    delete_exercise_mark: (a) => {
      state.marks = state.marks.filter((m) => m.id !== a.markId);
      return null;
    },
  };
  return { state, handlers };
}
