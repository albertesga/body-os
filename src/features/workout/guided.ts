// Position and starting values of the guided workout, derived from what is stored: closing
// the app loses nothing and it reopens on the same set.
import type { ExerciseDetail } from "../../ipc/bindings/ExerciseDetail";
import type { PlannedPrescription } from "../../ipc/bindings/PlannedPrescription";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import type { WorkoutSet } from "../../ipc/bindings/WorkoutSet";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";

export type Position = { exercise: WorkoutExercise; set: WorkoutSet };

export const pendingSet = (e: WorkoutExercise) => (e.status === "skipped" ? undefined : e.sets.find((s) => s.completed_at === null));

export const completedSets = (e: WorkoutExercise) => e.sets.filter((s) => s.completed_at !== null);

/** First set to do: in the exercise the user jumped to, else in session order. */
export function position(view: WorkoutView, jumpTo?: number): Position | undefined {
  const list = view.session.exercises;
  for (const exercise of [...list.filter((e) => e.id === jumpTo), ...list]) {
    const set = pendingSet(exercise);
    if (set) return { exercise, set };
  }
  return undefined;
}

export type StartValues = { load_kg: number | null; reps: number | null; duration_s: number | null };

/** Values shown before touching anything: accepted target, else the previous set of this
 * session, else last time (both come stored in the draft set), else the bottom of the
 * planned range. A load is never made up. */
export function startValues(exercise: WorkoutExercise, set: WorkoutSet, detail: ExerciseDetail | undefined): StartValues {
  const draft = set.values;
  const previous = detail?.target ? undefined : completedSets(exercise).filter((s) => !s.values.is_warmup).at(-1)?.values;
  const from = previous ?? draft;
  const p = exercise.planned;
  return {
    load_kg: from.load_kg,
    reps: p.duration_s && !p.reps ? null : (from.reps ?? p.reps?.min ?? null),
    duration_s: p.duration_s && !p.reps ? (from.duration_s ?? p.duration_s.min) : null,
  };
}

export const isTimed = (p: PlannedPrescription) => p.duration_s !== null && p.reps === null;

/** "Haz 6 a 8 repeticiones" / "Aguanta entre 30 y 45 segundos". */
export function goalText(p: PlannedPrescription): string {
  if (isTimed(p)) {
    const { min, max } = p.duration_s!;
    return min === max ? `Aguanta ${min} segundos.` : `Aguanta entre ${min} y ${max} segundos.`;
  }
  if (!p.reps) return "Haz las repeticiones que tocan.";
  const { min, max } = p.reps;
  return min === max ? `Haz ${min} repeticiones.` : `Haz de ${min} a ${max} repeticiones.`;
}
