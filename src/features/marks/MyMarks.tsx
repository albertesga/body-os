// "My marks": one drawing per exercise with its best mark, from workouts or written by hand,
// and the evolution of the chosen one.
import { useState } from "react";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseMarks } from "../../ipc/bindings/ExerciseMarks";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { zoneOf } from "../../shared/zones";
import { ExerciseEvolution } from "./ExerciseEvolution";
import { RECORD_KIND_LABELS, markText } from "./labels";
import type { Removed } from "./RemovedMark";

const SHOWN = 8;

export function MyMarks(props: {
  marks: ExerciseMarks[];
  byId: ReadonlyMap<string, Exercise>;
  unit: WeightUnit;
  today: string;
  /** In plain words, what goes up and what goes down. */
  sentence: string;
  chosen: string | undefined;
  onChoose: (exerciseId: string) => void;
  refreshKey: number;
  onChanged: () => void;
  onRemoved: (removed: Removed) => void;
}) {
  const { byId, unit } = props;
  const [all, setAll] = useState(false);
  const known = props.marks.filter((m) => byId.has(m.exercise_id));
  const tiles = all ? known : known.slice(0, SHOWN);
  const chosen = known.find((m) => m.exercise_id === props.chosen) ?? known[0];
  const exercise = chosen && byId.get(chosen.exercise_id);
  return (
    <>
      <p className="lead">{props.sentence}</p>
      <div className="lift-tabs" role="group" aria-label="Elige un ejercicio">
        {(chosen && !tiles.includes(chosen) ? [chosen, ...tiles] : tiles).map((m) => {
          const e = byId.get(m.exercise_id);
          if (!e) return null;
          return (
            <button key={m.exercise_id} type="button" data-zone={zoneOf(e)} aria-pressed={m === chosen} onClick={() => props.onChoose(m.exercise_id)}>
              <ExerciseArt exercise={e} decorative />
              <span>{e.name.es}</span>
              <span className="small">{RECORD_KIND_LABELS[m.kind]}</span>
              <span className="display">{markText(m.kind, m.best, unit)}</span>
              {m.first && <span className="small">Empezaste con {markText(m.kind, m.first, unit)}</span>}
            </button>
          );
        })}
      </div>
      {!all && known.length > SHOWN && (
        <button type="button" className="btn-text" onClick={() => setAll(true)}>
          Ver los {known.length} ejercicios
        </button>
      )}
      {exercise && (
        <section aria-labelledby="evolution-title">
          <h3 id="evolution-title">Evolución de {exercise.name.es}</h3>
          <ExerciseEvolution
            key={exercise.id}
            exercise={exercise}
            byId={byId}
            today={props.today}
            bare
            refreshKey={props.refreshKey}
            onChanged={props.onChanged}
            onRemoved={props.onRemoved}
          />
        </section>
      )}
    </>
  );
}
