// Best mark of one exercise, how it has changed and the marks written by hand, which can be
// corrected or removed. Used in Progress and in the exercise sheet.
import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseMark } from "../../ipc/bindings/ExerciseMark";
import { formatLoad } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { ProgressChart } from "../history/ProgressChart";
import { ESTIMATE_NOTE, WITHOUT_RIR_NOTE } from "../workout/labels";
import { RECORD_KIND_LABELS, markText, shortDay } from "./labels";
import { MarkLayer } from "./MarkLayer";
import { RemovedMark, type Removed } from "./RemovedMark";

const SHOWN = 5;

export function ExerciseEvolution(props: {
  exercise: Exercise;
  byId: ReadonlyMap<string, Exercise>;
  today: string;
  /** The best mark is already on screen. */
  bare?: boolean;
  /** Changes when the marks changed outside. */
  refreshKey?: number;
  onChanged?: () => void;
  /** Who offers to undo it, when it is not this block (the exercise may leave the screen). */
  onRemoved?: (removed: Removed) => void;
}) {
  const { exercise } = props;
  const known = useLoad(
    useCallback(
      () => Promise.all([api.getExerciseProgress(exercise.id, null), api.listExerciseMarks(exercise.id), api.getTrainingSettings()]),
      [exercise.id],
    ),
  );
  const [editing, setEditing] = useState<ExerciseMark | "new">();
  const [removed, setRemoved] = useState<Removed>();
  const [error, setError] = useState<string>();
  const [all, setAll] = useState(false);
  const addRef = useRef<HTMLButtonElement>(null);
  // Something changed outside: read again, keeping what is on screen meanwhile.
  const { reload } = known;
  const seen = useRef(props.refreshKey);
  useEffect(() => {
    if (seen.current !== props.refreshKey) reload();
    seen.current = props.refreshKey;
  }, [props.refreshKey, reload]);

  if (known.error && !known.data)
    return (
      <p className="banner banner-error" role="alert">
        {known.error}
      </p>
    );
  if (!known.data) return <p className="loading">Cargando…</p>;
  const [progress, [marks], { weight_unit: unit }] = known.data;
  const kind = marks?.kind ?? progress.kind;

  const changed = () => {
    setError(undefined);
    reload();
    props.onChanged?.();
  };
  const remove = async (m: ExerciseMark) => {
    try {
      await api.deleteExerciseMark(m.id);
      const gone = { mark: m, text: markText(kind, m, unit) };
      changed();
      if (props.onRemoved) props.onRemoved(gone);
      else setRemoved(gone);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const written = marks?.marks ?? [];
  const without = progress.points.some((p) => p.e1rm_kg !== null && p.e1rm_without_rir);

  return (
    <div className="evolution">
      {!props.bare && (
        <p className="mark-best">
          {marks ? (
            <>
              <strong className="display">{markText(kind, marks.best, unit)}</strong>{" "}
              <span className="muted">
                {RECORD_KIND_LABELS[kind]}, {shortDay(marks.best.performed_at)}
              </span>
            </>
          ) : (
            "Aún no tienes ninguna."
          )}
        </p>
      )}
      {marks?.heaviest && (
        <p>
          Con más peso añadido: <strong>{markText(kind, marks.heaviest, unit)}</strong>.
        </p>
      )}
      {marks?.best_e1rm_kg != null && (
        <p>
          1RM estimado: <strong>≈ {formatLoad(marks.best_e1rm_kg, unit)}</strong>
        </p>
      )}
      {progress.points.length > 1 && <ProgressChart progress={progress} unit={unit} />}
      {marks && !progress.enough_for_trend && <p className="muted small">Con 3 registros o más se empieza a ver si subes.</p>}
      {kind === "load" && progress.points.length > 1 && (
        <p className="muted small">
          {ESTIMATE_NOTE}
          {without && ` Algún punto va ${WITHOUT_RIR_NOTE}.`}
        </p>
      )}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {removed && (
        <RemovedMark
          key={removed.mark.id}
          removed={removed}
          onRestored={() => {
            setRemoved(undefined);
            changed();
            addRef.current?.focus();
          }}
        />
      )}
      <button type="button" className="btn" ref={addRef} onClick={() => setEditing("new")}>
        {marks ? "Apuntar otra marca" : "Apuntar tu primera marca"}
      </button>
      {written.length > 0 && (
        <ul className="mark-list" aria-label="Marcas apuntadas a mano">
          {(all ? written : written.slice(0, SHOWN)).map((m) => {
            const text = markText(kind, m, unit);
            const day = shortDay(`${m.performed_on}T12:00:00`);
            return (
              <li key={m.id}>
                <strong>{text}</strong>
                <span className="muted">
                  {day}
                  {m.rir !== null && `, RIR ${m.rir}`}
                </span>
                <span className="mark-actions">
                  <button type="button" className="btn-text" aria-label={`Corregir ${text} del ${day}`} onClick={() => setEditing(m)}>
                    Corregir
                  </button>
                  <button type="button" className="btn-text" aria-label={`Quitar ${text} del ${day}`} onClick={() => void remove(m)}>
                    Quitar
                  </button>
                </span>
              </li>
            );
          })}
          {!all && written.length > SHOWN && (
            <li>
              <button type="button" className="btn-text" onClick={() => setAll(true)}>
                Ver las {written.length}
              </button>
            </li>
          )}
        </ul>
      )}
      {editing && (
        <MarkLayer
          byId={props.byId}
          today={props.today}
          exerciseId={exercise.id}
          mark={editing === "new" ? undefined : editing}
          onSaved={() => {
            setEditing(undefined);
            setRemoved(undefined);
            changed();
          }}
          onClose={() => setEditing(undefined)}
        />
      )}
    </div>
  );
}
