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

const SHOWN = 5;

export function ExerciseEvolution(props: {
  exercise: Exercise;
  byId: ReadonlyMap<string, Exercise>;
  today: string;
  /** The best mark is already on screen. */
  bare?: boolean;
  onChanged?: () => void;
}) {
  const { exercise } = props;
  const known = useLoad(
    useCallback(
      () => Promise.all([api.getExerciseProgress(exercise.id, null), api.listExerciseMarks(exercise.id), api.getTrainingSettings()]),
      [exercise.id],
    ),
  );
  const [editing, setEditing] = useState<ExerciseMark | "new">();
  const [removed, setRemoved] = useState<ExerciseMark>();
  const [error, setError] = useState<string>();
  const [all, setAll] = useState(false);
  const undoRef = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (removed) undoRef.current?.focus();
  }, [removed]);

  if (known.error && !known.data)
    return (
      <p className="banner banner-error" role="alert">
        {known.error}
      </p>
    );
  if (!known.data) return <p className="loading">Cargando…</p>;
  const [progress, [marks], { weight_unit: unit }] = known.data;
  const { kind } = progress;

  const changed = () => {
    setError(undefined);
    known.reload();
    props.onChanged?.();
  };
  const remove = async (m: ExerciseMark) => {
    try {
      await api.deleteExerciseMark(m.id);
      setRemoved(m);
      changed();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const restore = async (m: ExerciseMark) => {
    try {
      const { performed_at, performed_on, load_kg, reps, duration_s, rir } = m;
      await api.saveExerciseMark(null, { exercise_id: m.exercise_id, performed_at, performed_on, load: load_kg, unit: "kg", reps, duration_s, rir });
      setRemoved(undefined);
      changed();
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
        <p className="banner undo" role="status" tabIndex={-1} ref={undoRef}>
          Has quitado {markText(kind, removed, unit)}.{" "}
          <button type="button" className="btn-text" onClick={() => void restore(removed)}>
            Deshacer
          </button>
        </p>
      )}
      <button type="button" className="btn" onClick={() => setEditing("new")}>
        {marks ? "Apuntar otra marca" : "Apuntar tu primera marca"}
      </button>
      {written.length > 0 && (
        <ul className="mark-list" aria-label="Marcas apuntadas a mano">
          {(all ? written : written.slice(0, SHOWN)).map((m) => {
            const text = markText(kind, m, unit);
            const day = shortDay(m.performed_at);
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
