import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { MusclePerformance } from "../../ipc/bindings/MusclePerformance";
import type { PeriodKind } from "../../ipc/bindings/PeriodKind";
import type { RegionStatus } from "../../ipc/bindings/RegionStatus";
import type { SeriesPoint } from "../../ipc/bindings/SeriesPoint";
import { todayIso } from "../../shared/dates";
import { ROLE_LABELS } from "../exercises/labels";
import { HistoryChart } from "./HistoryChart";
import { ACTIVITY_LABELS, TARGET_STATE_LABELS, TREND_HINTS, TREND_LABELS, TREND_REASON_LABELS, fmt, fmtDay } from "./labels";

/** "Métricas" section of the muscle panel: real data of the muscle for the period. */
export function MusclePerformanceSection(props: {
  muscleId: string;
  status?: RegionStatus;
  period: PeriodKind;
  today: string;
  exerciseName: (id: string) => Exercise | undefined;
  version: number;
}) {
  const [data, setData] = useState<MusclePerformance>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    api.getMusclePerformance(props.muscleId, props.period, props.today).then(
      (d) => live && setData(d),
      (e) => live && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [props.muscleId, props.period, props.today, props.version]);

  const st = props.status;
  const name = (id: string) => props.exerciseName(id)?.name.es ?? "Ejercicio no disponible";
  const e1rm: SeriesPoint[] = (data?.reference?.points ?? []).flatMap((p) =>
    p.e1rm_kg === null ? [] : [{ on: todayIso(new Date(p.started_at)), at: p.started_at, value: p.e1rm_kg, estimated: true }],
  );
  return (
    <section className="panel-metrics" aria-labelledby="ph-metrics">
      <h3 id="ph-metrics">Métricas</h3>
      {st && (
        <p className="small">
          Estado: <strong>{ACTIVITY_LABELS[st.activity]}</strong>
          {st.trend && (
            <>
              {" "}
              · 1RM estimado{data?.reference_exercise_id ? ` de ${name(data.reference_exercise_id)}` : ""}: <strong>{TREND_LABELS[st.trend]}</strong>
              {st.trend_reason ? ` (${TREND_REASON_LABELS[st.trend_reason]})` : ""}
              {(st.trend !== "insufficient" || st.trend_reason === "few-sessions") && <span className="muted"> — {TREND_HINTS[st.trend]}</span>}
            </>
          )}
        </p>
      )}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!data && !error && <p className="muted small">Cargando…</p>}
      {data && (
        <>
          <h4>Ejercicios</h4>
          {data.exercises.length === 0 ? (
            <p className="muted small">Sin ejercicios seleccionados.</p>
          ) : (
            <ul className="sel-list small">
              {data.exercises.map((x) => (
                <li key={x.exercise_id}>
                  {name(x.exercise_id)} <span className="tag tag-role">{ROLE_LABELS[x.role]}</span>
                </li>
              ))}
            </ul>
          )}

          <h4>Volumen semanal</h4>
          {data.weeks.every((w) => w.done_direct + w.done_indirect === 0 && w.planned_direct === null) ? (
            <p className="muted small">Sin series realizadas.</p>
          ) : (
            <ul className="small week-sets">
              {data.weeks.map((w) => (
                <li key={w.week_start}>
                  Semana del {fmtDay(w.week_start)}: {w.done_direct} directas realizadas
                  {w.done_indirect ? ` (+${w.done_indirect} indirectas)` : ""}
                  {w.planned_direct === null
                    ? " · sin plan"
                    : ` · ${w.planned_direct} planificadas${w.planned_indirect ? ` (+${w.planned_indirect} indirectas)` : ""}`}
                </li>
              ))}
              <li className="muted">Series de trabajo completadas; estabilizadores no cuentan.</li>
            </ul>
          )}

          <h4>Histórico</h4>
          {data.reference_exercise_id ? (
            <HistoryChart title={`1RM estimado · ${name(data.reference_exercise_id)}`} points={e1rm} unit="kg" />
          ) : (
            <p className="muted small">Sin ejercicio de referencia.</p>
          )}

          <h4>Última evaluación</h4>
          {data.assessments.every((a) => a.latest === null) ? (
            <p className="muted small">Sin evaluaciones.</p>
          ) : (
            <ul className="small">
              {data.assessments
                .filter((a) => a.latest)
                .map((a) => (
                  <li key={a.metric_id}>
                    {a.name}: {fmt(a.latest!.value, a.display_unit, a.display_step_si)} · {fmtDay(a.latest!.on)}
                  </li>
                ))}
            </ul>
          )}

          <h4>Objetivos</h4>
          {data.targets.length === 0 ? (
            <p className="muted small">Sin objetivos.</p>
          ) : (
            <ul className="small">
              {data.targets.map((t) => (
                <li key={t.status.target.id}>
                  {t.name}: {fmt(t.status.target.value_si, t.display_unit, t.display_step_si)} · {TARGET_STATE_LABELS[t.status.state]}
                  {t.status.progress_pct !== null && t.status.state !== "reached" ? ` (${t.status.progress_pct} %)` : ""}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </section>
  );
}
