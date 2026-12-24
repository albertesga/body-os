import { useCallback, useState } from "react";
import { api } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { zoneOf } from "../../shared/zones";
import { EQUIPMENT_KIND_LABELS } from "../exercises/labels";

/** Exercises that can take the place of the current one: its own variants first, then those of
 * the same movement pattern and nature (strength, mobility or jumps); the very demanding ones last. */
export function alternatives(current: WorkoutExercise, exercises: Exercise[]): Exercise[] {
  const from = exercises.find((e) => e.id === current.exercise_id);
  if (!from) return [];
  const nature = (e: Exercise) => (e.prescription_kind === "mobility" || e.prescription_kind === "plyometric" ? e.prescription_kind : "strength");
  const close = new Set([...from.variants, ...from.regressions, ...from.progressions]);
  return exercises
    .filter((e) => e.id !== current.exercise_id && !e.deprecated && !e.archived && ((e.pattern === from.pattern && nature(e) === nature(from)) || close.has(e.id)))
    .sort((a, b) => Number(!!a.only_on_request) - Number(!!b.only_on_request) || Number(close.has(b.id)) - Number(close.has(a.id)) || a.name.es.localeCompare(b.name.es, "es"));
}

export function SwapPicker(props: { current: WorkoutExercise; exercises: Exercise[]; onPick: (id: string) => Promise<void>; onClose: () => void }) {
  const pattern = props.exercises.find((e) => e.id === props.current.exercise_id)?.pattern ?? null;
  const doable = useLoad(
    useCallback(
      () =>
        api.searchExercises({ query: null, muscle_id: null, participation: null, pattern: null, equipment: null, level: null, favorites_only: false, custom_only: false, my_equipment_only: true }),
      [],
    ),
  );
  const [every, setEvery] = useState(false);
  const all = alternatives(props.current, props.exercises);
  const mine = doable.data && new Set(doable.data);
  const list = every || !mine ? all : all.filter((e) => mine.has(e.id));
  return (
    <Layer label="Cambiar ejercicio" closeLabel="Volver a la sesión" onClose={props.onClose}>
      <div className="page-pad">
        <div className="page-head">
          <div>
            <h1>Cambia {props.current.exercise_name}</h1>
            <p className="lead">{pattern ? "Solo para hoy. Hacen un trabajo parecido." : "Este ejercicio ya no está en la biblioteca. Sáltalo y añade otro desde la lista."}</p>
          </div>
        </div>
        {doable.data === undefined && !doable.error ? (
          <p className="loading">Cargando…</p>
        ) : (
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
        )}
        {list.length < all.length && doable.data && (
          <p>
            <button type="button" className="btn btn-ghost" onClick={() => setEvery(true)}>
              Ver también los que piden otro material
            </button>
          </p>
        )}
      </div>
    </Layer>
  );
}
