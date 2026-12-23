// Position and starting values of the guided workout, derived from what is stored: closing
// the app loses nothing and it reopens on the same set.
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

/** Values shown before touching anything. Rust keeps the proposal in the draft set (accepted
 * target, else the previous set, else last time); without one, the bottom of the planned
 * range. A load is never made up. */
export function startValues(exercise: WorkoutExercise, set: WorkoutSet): StartValues {
  const { load_kg, reps, duration_s } = set.values;
  const p = exercise.planned;
  return isTimed(p) ? { load_kg, reps: null, duration_s: duration_s ?? p.duration_s!.min } : { load_kg, reps: reps ?? p.reps?.min ?? null, duration_s: null };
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
