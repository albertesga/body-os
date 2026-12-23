import type { Exercise } from "../../ipc/bindings/Exercise";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { zoneOf } from "../../shared/zones";
import { EQUIPMENT_KIND_LABELS } from "../exercises/labels";

/** Exercises that can take the place of the current one: same movement pattern. */
export function alternatives(current: WorkoutExercise, exercises: Exercise[]): Exercise[] {
  const from = exercises.find((e) => e.id === current.exercise_id);
  const close = new Set([...(from?.variants ?? []), ...(from?.regressions ?? []), ...(from?.progressions ?? [])]);
  return exercises
    .filter((e) => e.id !== current.exercise_id && !e.deprecated && !e.archived && (!from || e.pattern === from.pattern || close.has(e.id)))
    .sort((a, b) => Number(close.has(b.id)) - Number(close.has(a.id)) || a.name.es.localeCompare(b.name.es, "es"));
}

export function SwapPicker(props: { current: WorkoutExercise; exercises: Exercise[]; onPick: (id: string) => Promise<void>; onClose: () => void }) {
  const list = alternatives(props.current, props.exercises);
  return (
    <Layer label="Cambiar ejercicio" closeLabel="Volver a la sesión" onClose={props.onClose}>
      <div className="page-pad">
        <div className="page-head">
          <div>
            <h1>Cambia {props.current.exercise_name}</h1>
            <p className="lead">Solo para hoy. Hacen un trabajo parecido.</p>
          </div>
        </div>
        <ul className="tile-grid">
          {list.map((e) => (
            <li key={e.id}>
              <button type="button" className="tile" data-zone={zoneOf(e)} onClick={() => void props.onPick(e.id)}>
                <ExerciseArt exercise={e} decorative />
                <span className="tile-name">{e.name.es}</span>
                <span className="tile-note">{e.equipment[0]?.map((k) => EQUIPMENT_KIND_LABELS[k]).join(" y ").toLowerCase()}</span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </Layer>
  );
}
