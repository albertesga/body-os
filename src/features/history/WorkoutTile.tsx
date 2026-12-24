// A logged workout as a tile: the drawing of its first exercise in the colour of its zone.
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { WorkoutSummary } from "../../ipc/bindings/WorkoutSummary";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import { zoneOf } from "../../shared/zones";

/** The summary names its exercises, so they are looked up by name. */
export const byName = (exercises: Exercise[]): ReadonlyMap<string, Exercise> => new Map(exercises.map((e) => [e.name.es, e]));

/** The year only when it is not the current one. */
function day(utc: string): string {
  const d = new Date(utc);
  const year = d.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
  return d.toLocaleDateString("es-ES", { weekday: "long", day: "numeric", month: "long", year });
}

export function workoutFacts(w: Pick<WorkoutSummary, "completed_sets" | "duration_s">): string {
  const sets = `${w.completed_sets} ${w.completed_sets === 1 ? "serie" : "series"}`;
  const min = Math.round((w.duration_s ?? 0) / 60);
  return min > 0 ? `${sets}, ${min} min` : sets;
}

export function WorkoutTile(props: { workout: WorkoutSummary; exercises: ReadonlyMap<string, Exercise>; onOpen: () => void }) {
  const { workout: w } = props;
  const first = w.exercises[0];
  const e = first === undefined ? undefined : props.exercises.get(first);
  return (
    <button type="button" className="tile workout-tile" data-zone={e ? zoneOf(e) : undefined} onClick={props.onOpen}>
      {first !== undefined && <ExerciseArt exercise={e ?? { name: { es: first, en: first } }} decorative />}
      <span className="tile-name">{sessionName(w.title)}</span>
      <span>{day(w.started_at)}</span>
      {w.exercises.length > 0 && <span className="small">{w.exercises.join(", ")}</span>}
      <span className="tile-note">
        {workoutFacts(w)}
        {w.status === "cancelled" && <span className="tag">Cancelado</span>}
        {w.edited_at && <span className="tag">Editado</span>}
      </span>
    </button>
  );
}
