import { useState } from "react";
import type { DecisionKind } from "../../ipc/bindings/DecisionKind";
import type { ExerciseSummary } from "../../ipc/bindings/ExerciseSummary";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import { formatNumber, parseNumber, toDisplay } from "../../shared/units";
import {
  deltaText,
  E1RM_EXCLUSION_LABELS,
  ESTIMATE_NOTE,
  markText,
  OPTIONAL_PROGRESS,
  PAIN_ADVICE,
  recommendationReason,
  recommendationTarget,
  SAME_EXERCISE_NOTE,
} from "./labels";

export function ExerciseSummaryPanel(props: {
  exercise: WorkoutExercise;
  summary: ExerciseSummary;
  unit: WeightUnit;
  readOnly?: boolean;
  onDecide: (decision: DecisionKind, load: number | null, reps: number[]) => Promise<string | undefined>;
}) {
  const { summary: s, unit, exercise } = props;
  const r = s.recommendation;
  const [editing, setEditing] = useState(false);
  const [load, setLoad] = useState(r?.load_kg != null ? formatNumber(toDisplay(r.load_kg, unit)) : "");
  const [reps, setReps] = useState(r ? r.reps_target.join(", ") : "");
  const [error, setError] = useState<string>();
  const done = exercise.sets.filter((x) => x.completed_at !== null).map((x) => x.values);
  const estimate = s.current?.kind === "e1rm" || s.previous_best?.kind === "e1rm";
  const delta = deltaText(s, unit);
  const decision = exercise.decision;

  const accept = async (custom: boolean) => {
    if (!r) return;
    let l: number | null = r.load_kg !== null ? toDisplay(r.load_kg, unit) : null;
    let target = r.reps_target;
    if (custom) {
      const parsed = parseNumber(load);
      const list = reps.split(/[,\s]+/).filter(Boolean).map(Number);
      if (parsed === undefined || list.some((n) => !Number.isInteger(n))) {
        setError("Revisa la carga y las repeticiones.");
        return;
      }
      l = parsed;
      target = list;
    }
    const err = await props.onDecide("accepted", l, target);
    setError(err);
    if (!err) setEditing(false);
  };

  return (
    <section className="summary" aria-label={`Resumen de ${exercise.exercise_name}`}>
      <dl className="summary-marks">
        <div>
          <dt>Mejor marca anterior</dt>
          <dd>{s.previous_best ? markText(s.previous_best, unit) : "Primera sesión registrada"}</dd>
        </div>
        <div>
          <dt>Hoy</dt>
          <dd>{markText(s.current, unit)}</dd>
          {s.current?.e1rm_excluded && <dd className="muted small">Sin 1RM estimado: {E1RM_EXCLUSION_LABELS[s.current.e1rm_excluded]}</dd>}
        </div>
        {delta && (
          <div>
            <dt>Diferencia</dt>
            <dd>
              {delta}
              {estimate && " (estimación)"}
            </dd>
          </div>
        )}
      </dl>
      {estimate && <p className="muted small">{ESTIMATE_NOTE} {s.current?.without_rir || s.previous_best?.without_rir ? "Sin RIR: puede infraestimar." : ""}</p>}
      <p className="muted small">{SAME_EXERCISE_NOTE}</p>
      {s.pain_reported && (
        <p className="banner banner-warn small" role="note">
          {PAIN_ADVICE}
        </p>
      )}
      {r && (
        <div className="recommendation">
          <h4>Próxima sesión</h4>
          <p className="rec-target">{recommendationTarget(r, unit)}</p>
          <p>{recommendationReason(r, done, exercise.planned, unit)}</p>
          <p className="muted small">{OPTIONAL_PROGRESS}</p>
          {decision && !editing ? (
            <p className="decision" role="status">
              {decision.decision === "accepted"
                ? `Objetivo aceptado: ${decision.load_kg !== null ? `${formatNumber(toDisplay(decision.load_kg, unit))} ${unit} × ` : ""}${decision.reps_target.join(", ")}`
                : "Recomendación rechazada: la próxima vez se propondrá tu último resultado."}
            </p>
          ) : null}
          {!props.readOnly && !editing && (
            <div className="sheet-actions">
              <button type="button" className="btn btn-primary" onClick={() => void accept(false)}>
                Aceptar
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => setEditing(true)}>
                Editar
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => void props.onDecide("rejected", null, []).then(setError)}
              >
                Rechazar
              </button>
            </div>
          )}
          {editing && (
            <form
              className="inline-form"
              aria-label="Editar objetivo"
              onSubmit={(e) => {
                e.preventDefault();
                void accept(true);
              }}
            >
              {r.load_kg !== null && (
                <label>
                  Carga ({unit})
                  <input inputMode="decimal" value={load} onChange={(e) => setLoad(e.target.value)} />
                </label>
              )}
              <label>
                Repeticiones por serie
                <input value={reps} onChange={(e) => setReps(e.target.value)} />
              </label>
              <button type="submit" className="btn btn-primary">
                Aceptar con cambios
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => setEditing(false)}>
                Cancelar
              </button>
            </form>
          )}
        </div>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
    </section>
  );
}
