import { useState, type FormEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AttemptResult } from "../../ipc/bindings/AttemptResult";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import { parseNumber } from "../../shared/units";
import { nowTime, toUtcInstant } from "../assessment/labels";
import { PAIN_ADVICE } from "../workout/labels";
import { PRACTICE_NOTE, criterionText, fromUnit, unitLabel } from "./labels";
import { Stopwatch } from "./Stopwatch";

/** Records one attempt: stage (skills), achieved or not, duration (stopwatch, editable),
 * repetitions or value, notes. Rust decides whether the stage is reached. */
export function AttemptForm(props: {
  detail: GoalDetail;
  today: string;
  onSaved: (r: AttemptResult) => void;
  onCancel: () => void;
  onRecordResult?: () => void;
  /** Stage chosen from its phase. */
  initialStageId?: number | null;
}) {
  const { detail } = props;
  const s = detail.summary;
  const isSkill = s.goal.kind === "skill";
  const isPerf = s.goal.kind === "performance";
  const firstOpen = detail.stages.find((st) => !st.reached_at) ?? detail.stages[detail.stages.length - 1];
  const [stageId, setStageId] = useState<number | null>(props.initialStageId ?? firstOpen?.id ?? null);
  const [success, setSuccess] = useState(true);
  const [day, setDay] = useState(props.today);
  const [time, setTime] = useState(nowTime());
  const [duration, setDuration] = useState("");
  const [value, setValue] = useState("");
  const [notes, setNotes] = useState("");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const stage = detail.stages.find((st) => st.id === stageId);
  const unit = s.display_unit;

  async function submit(e: FormEvent) {
    e.preventDefault();
    const d = parseNumber(duration);
    const v = parseNumber(value);
    if (d === undefined || v === undefined) {
      setError("Escribe números válidos.");
      return;
    }
    setBusy(true);
    setError(undefined);
    try {
      const r = await api.recordGoalAttempt(
        {
          goal_id: s.goal.id,
          stage_id: isSkill ? stageId : null,
          performed_at: toUtcInstant(day, time),
          performed_on: day,
          success: isSkill ? success : true,
          value_si: v === null ? null : unit && !isSkill ? fromUnit(v, unit) : v,
          duration_s: d,
          notes: notes.trim() || null,
        },
        props.today,
      );
      props.onSaved(r);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="attempt-form" onSubmit={(e) => void submit(e)} aria-label="Registrar intento">
      {detail.stop_text ? (
        <p className="banner banner-warn" role="note">
          {detail.stop_text} <span className="muted">(pauta de la app, sin referencia verificada)</span>
        </p>
      ) : (
        <p className="muted small" role="note">
          {PAIN_ADVICE}
        </p>
      )}
      {isPerf && (
        <p className="muted small">
          {PRACTICE_NOTE}.{" "}
          {props.onRecordResult && (
            <button type="button" className="btn btn-ghost small" onClick={props.onRecordResult}>
              Registrar resultado
            </button>
          )}
        </p>
      )}
      {isSkill && (
        <div className="row-fields">
          <label className="field">
            Etapa
            <select value={stageId ?? ""} onChange={(e) => setStageId(Number(e.target.value))}>
              {detail.stages.map((st) => (
                <option key={st.id} value={st.id}>
                  {st.position}. {st.name}
                  {st.criterion ? ` (${criterionText(st.criterion)})` : ""}
                  {st.reached_at ? " ✓" : ""}
                </option>
              ))}
            </select>
          </label>
          <label className="check">
            <input type="checkbox" checked={success} onChange={(e) => setSuccess(e.target.checked)} />
            Logrado
          </label>
        </div>
      )}
      <div className="row-fields">
        <label className="field">
          Día
          <input type="date" value={day} max={props.today} onChange={(e) => setDay(e.target.value)} />
        </label>
        <label className="field">
          Hora
          <input type="time" value={time} onChange={(e) => setTime(e.target.value)} />
        </label>
      </div>
      <div className="row-fields">
        <label className="field">
          Duración (s)
          <input inputMode="decimal" value={duration} onChange={(e) => setDuration(e.target.value)} />
        </label>
        <Stopwatch onStop={(sec) => setDuration(String(sec).replace(".", ","))} />
      </div>
      {(isSkill ? stage?.criterion?.kind === "reps" : true) && (
        <label className="field">
          {isSkill ? "Repeticiones" : `Valor${unit ? ` (${unitLabel(unit)})` : ""}`}
          <input inputMode="decimal" value={value} onChange={(e) => setValue(e.target.value)} />
        </label>
      )}
      <label className="field">
        Notas
        <textarea value={notes} maxLength={2000} rows={2} onChange={(e) => setNotes(e.target.value)} />
      </label>
      <div className="form-actions">
        {error && (
          <p className="field-error" role="alert">
            {error}
          </p>
        )}
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>
          Cancelar
        </button>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar intento
        </button>
      </div>
    </form>
  );
}
