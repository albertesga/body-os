import { useState } from "react";
import type { DecisionKind } from "../../ipc/bindings/DecisionKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseDetail } from "../../ipc/bindings/ExerciseDetail";
import type { SetInput } from "../../ipc/bindings/SetInput";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import { formatNumber, toDisplay } from "../../shared/units";
import { muscleLabel } from "../exercises/labels";
import type { Autosave } from "./autosave";
import { ExerciseSummaryPanel } from "./ExerciseSummaryPanel";
import { ITEM_STATUS_LABELS, ORIGIN_LABELS, prescriptionText, restText, setsText } from "./labels";
import { SetRow } from "./SetRow";

export type CardActions = {
  autosave: Autosave;
  saveSet: (setId: number, input: SetInput) => Promise<string | undefined>;
  completeSet: (setId: number, input: SetInput) => Promise<string | undefined>;
  deleteSet: (setId: number) => void;
  addSet: () => void;
  skip: (skipped: boolean) => void;
  substitute: (exerciseId: string) => void;
  move: (delta: number) => void;
  decide: (decision: DecisionKind, load: number | null, reps: number[]) => Promise<string | undefined>;
};

export function ExerciseCard(props: {
  item: WorkoutExercise;
  detail: ExerciseDetail | undefined;
  exercise: Exercise | undefined;
  alternatives: Exercise[];
  original: Exercise | undefined;
  unit: WeightUnit;
  index: number;
  count: number;
  readOnly?: boolean;
  defaultOpen?: boolean;
  actions?: CardActions;
  onDragStart?: () => void;
  onDrop?: () => void;
}) {
  const { item, detail, exercise, unit } = props;
  const [open, setOpen] = useState(props.defaultOpen ?? false);
  const [showSummary, setShowSummary] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const completed = item.sets.filter((s) => s.completed_at !== null).length;
  const primary = exercise?.muscles.filter((m) => m.participation === "primary") ?? [];
  const secondary = exercise?.muscles.filter((m) => m.participation === "secondary") ?? [];
  const timed = item.planned.reps === null && item.planned.duration_s !== null;
  const a = props.actions;
  const summaryVisible = detail?.summary && (item.status === "done" || showSummary || props.readOnly);
  const target = detail?.target;

  return (
    <li
      className={`workout-exercise status-${item.status}`}
      aria-label={item.exercise_name}
      draggable={!props.readOnly}
      onDragStart={props.onDragStart}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        props.onDrop?.();
      }}
    >
      <div className="we-head">
        <button type="button" className="we-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className="we-name">{item.exercise_name}</span>
          <span className="muted small">
            {prescriptionText(item.planned)} · {completed}/{item.sets.length} series
          </span>
        </button>
        {item.origin !== "planned" && <span className="tag tag-proposed">{ORIGIN_LABELS[item.origin]}</span>}
        {item.status !== "pending" && <span className="tag">{ITEM_STATUS_LABELS[item.status]}</span>}
        {!props.readOnly && a && (
          <span className="we-order">
            <button type="button" className="icon-btn" disabled={props.index === 0} onClick={() => a.move(-1)} aria-label={`Subir ${item.exercise_name}`}>
              ↑
            </button>
            <button type="button" className="icon-btn" disabled={props.index === props.count - 1} onClick={() => a.move(1)} aria-label={`Bajar ${item.exercise_name}`}>
              ↓
            </button>
          </span>
        )}
      </div>
      {open && (
        <div className="we-body">
          {item.replaced_exercise_id && (
            <p className="muted small">Sustituye a {props.original?.name.es ?? item.replaced_exercise_id}</p>
          )}
          {detail && !detail.available && <p className="muted small">Ejercicio ya no disponible en la biblioteca.</p>}
          <dl className="we-facts">
            {primary.length > 0 && (
              <div>
                <dt>Principales</dt>
                <dd>{primary.map((m) => muscleLabel(m.muscle_id)).join(", ")}</dd>
              </div>
            )}
            {secondary.length > 0 && (
              <div>
                <dt>Secundarios</dt>
                <dd>{secondary.map((m) => muscleLabel(m.muscle_id)).join(", ")}</dd>
              </div>
            )}
            <div>
              <dt>Series</dt>
              <dd>{prescriptionText(item.planned)}</dd>
            </div>
            {item.planned.rir_target !== null && (
              <div>
                <dt>RIR objetivo</dt>
                <dd>RIR {item.planned.rir_target}</dd>
              </div>
            )}
            <div>
              <dt>Descanso</dt>
              <dd>{restText(item.planned.rest_s)}</dd>
            </div>
            {item.planned.load_intent && (
              <div>
                <dt>Carga</dt>
                <dd>{item.planned.load_intent}</dd>
              </div>
            )}
            {!props.readOnly && (
              <div>
                <dt>Carga anterior</dt>
                <dd>{detail && detail.last_sets.length > 0 ? `Última vez: ${setsText(detail.last_sets, unit)}` : "Sin registros anteriores"}</dd>
              </div>
            )}
            {!props.readOnly && target && (
              <div>
                <dt>Objetivo aceptado</dt>
                <dd>
                  {target.load_kg !== null ? `${formatNumber(toDisplay(target.load_kg, unit))} ${unit} × ` : ""}
                  {target.reps_target.join(", ")}
                </dd>
              </div>
            )}
          </dl>
          <ol className="sets">
            {item.sets.map((s, i) => (
              <SetRow
                key={`${s.id}-${unit}`}
                set={s}
                number={i + 1}
                unit={unit}
                timed={timed}
                external={detail?.external_load ?? true}
                incrementKg={detail?.increment_kg ?? 2.5}
                readOnly={props.readOnly}
                autosave={a?.autosave}
                onSave={(input) => a?.saveSet(s.id, input) ?? Promise.resolve(undefined)}
                onComplete={(input) => a?.completeSet(s.id, input) ?? Promise.resolve(undefined)}
                onDelete={() => a?.deleteSet(s.id)}
              />
            ))}
          </ol>
          {!props.readOnly && a && (
            <div className="sheet-actions">
              <button type="button" className="btn btn-ghost" onClick={a.addSet}>
                Añadir serie
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => a.skip(item.status !== "skipped")}>
                {item.status === "skipped" ? "Retomar ejercicio" : "Saltar ejercicio"}
              </button>
              <button type="button" className="btn btn-ghost" aria-expanded={choosing} disabled={completed > 0} onClick={() => setChoosing(!choosing)}>
                Cambiar ejercicio
              </button>
              {detail?.summary && item.status !== "done" && (
                <button type="button" className="btn btn-ghost" onClick={() => setShowSummary(true)}>
                  Ejercicio terminado
                </button>
              )}
            </div>
          )}
          {choosing && a && (
            <form
              className="inline-form"
              aria-label={`Cambiar ${item.exercise_name}`}
              onSubmit={(e) => {
                e.preventDefault();
                const id = new FormData(e.currentTarget).get("exercise");
                if (typeof id === "string" && id) {
                  setChoosing(false);
                  a.substitute(id);
                }
              }}
            >
              <label>
                Sustituir por
                <select name="exercise" defaultValue="">
                  <option value="">Elige…</option>
                  {props.alternatives.map((x) => (
                    <option key={x.id} value={x.id}>
                      {x.name.es}
                    </option>
                  ))}
                </select>
              </label>
              <button type="submit" className="btn">
                Cambiar
              </button>
            </form>
          )}
          {summaryVisible && detail?.summary && (
            <ExerciseSummaryPanel
              exercise={item}
              summary={detail.summary}
              unit={unit}
              readOnly={props.readOnly}
              onDecide={(d, l, r) => a?.decide(d, l, r) ?? Promise.resolve(undefined)}
            />
          )}
        </div>
      )}
    </li>
  );
}
