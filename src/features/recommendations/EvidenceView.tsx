import type { GoalEvidence } from "../../ipc/bindings/GoalEvidence";
import type { NextStep } from "../../ipc/bindings/NextStep";
import type { PowerEvidence } from "../../ipc/bindings/PowerEvidence";
import type { RecoveryEvidence } from "../../ipc/bindings/RecoveryEvidence";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { SeriesPoint } from "../../ipc/bindings/SeriesPoint";
import type { SideEvidence } from "../../ipc/bindings/SideEvidence";
import type { StagnationEvidence } from "../../ipc/bindings/StagnationEvidence";
import type { TrendSeries } from "../../ipc/bindings/TrendSeries";
import type { VolumeEvidence } from "../../ipc/bindings/VolumeEvidence";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { formatNumber } from "../../shared/units";
import { SIDE_LABELS, conditionsText } from "../assessment/labels";
import { HistoryChart } from "../dashboard/HistoryChart";
import { VERDICT_SHORT, fmtDay } from "../dashboard/labels";
import { DIFF_TREND_LABELS, MARK_LABELS, POWER_WARNING, RECOVERY_NOTE, SIDES_WARNING, markText, plural, valueText } from "./labels";

// Data behind one recommendation: tables with local dates and units, and a small chart
// when there is a series. Only what Rust returned; nothing is recomputed here.

const toPoints = (s: TrendSeries): SeriesPoint[] => s.points.map((p) => ({ on: p.on, at: p.on, value: p.value, estimated: p.estimated }));

const seriesTitle = (s: TrendSeries) => {
  const side = SIDE_LABELS[s.side];
  return side ? `${s.name} · ${side.toLowerCase()}` : s.name;
};

function Stagnation(props: { e: StagnationEvidence; wu: WeightUnit }) {
  const { e, wu } = props;
  return (
    <>
      <table className="report-table">
        <caption className="muted small">
          {MARK_LABELS[e.mark_kind]} por sesión ({e.sessions_in_window} en la ventana desde {fmtDay(e.window_from)}, {e.sessions_before} antes)
        </caption>
        <thead>
          <tr>
            <th scope="col">Fecha</th>
            <th scope="col">Marca</th>
            <th scope="col">Mejor serie</th>
            <th scope="col">RIR medio</th>
            <th scope="col">Series</th>
          </tr>
        </thead>
        <tbody>
          {e.sessions.map((s) => (
            <tr key={s.session_id}>
              <th scope="row">
                {fmtDay(s.on)} {s.in_window ? "" : <span className="muted small">(antes)</span>}
              </th>
              <td>
                {markText(s.mark_value, e.mark_kind, e.increment_kg, wu)}
                {s.mark_reps !== null && ` × ${s.mark_reps}`}
                {s.without_rir && <span className="muted small"> (estimado sin RIR)</span>}
              </td>
              <td>{s.best_load_kg === null ? "—" : `${valueText(s.best_load_kg, "kg", e.increment_kg, wu)} × ${s.best_load_reps ?? "—"}`}</td>
              <td>{s.avg_rir === null ? "—" : formatNumber(s.avg_rir)}</td>
              <td>
                {s.working_sets} <span className="muted small">({s.sets_with_rir} con RIR)</span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

function Volume(props: { e: VolumeEvidence }) {
  const { e } = props;
  return (
    <>
      <p className="small">
        Referencia: {e.reference === "target" ? "tu objetivo semanal de series directas" : "series directas planificadas (no tienes objetivo propio para este grupo)"}.
        Las indirectas se muestran aparte y no cuentan para el déficit.
      </p>
      <table className="report-table">
        <thead>
          <tr>
            <th scope="col">Semana</th>
            <th scope="col">Directas</th>
            <th scope="col">Indirectas</th>
            <th scope="col">Referencia</th>
            <th scope="col">Déficit</th>
          </tr>
        </thead>
        <tbody>
          {e.weeks.map((w) => (
            <tr key={w.week_start}>
              <th scope="row">Desde {fmtDay(w.week_start)}</th>
              <td>{formatNumber(w.done_direct)}</td>
              <td>{formatNumber(w.done_indirect)}</td>
              <td>{formatNumber(w.reference_sets)}</td>
              <td>{formatNumber(w.deficit)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {e.alternatives.length > 0 ? (
        <div>
          <p className="small">Ejercicios alternativos del grupo (no están en tu plan ni los has hecho estas semanas):</p>
          <ul className="small">
            {e.alternatives.map((a) => (
              <li key={a.exercise_id}>
                {a.name}
                {a.preferred && <span className="tag">elegido o favorito</span>}
              </li>
            ))}
          </ul>
        </div>
      ) : (
        <p className="small muted">Sin ejercicios alternativos disponibles con tu equipamiento.</p>
      )}
    </>
  );
}

function SeriesTable(props: { s: TrendSeries; wu: WeightUnit; conditions?: boolean }) {
  const { s, wu } = props;
  return (
    <table className="report-table">
      <thead>
        <tr>
          <th scope="col">Fecha</th>
          <th scope="col">Valor</th>
          <th scope="col">Cambio</th>
          {props.conditions && <th scope="col">Condiciones</th>}
        </tr>
      </thead>
      <tbody>
        {s.points.map((p, i) => (
          <tr key={`${p.on}-${i}`}>
            <th scope="row">{fmtDay(p.on)}</th>
            <td>
              {valueText(p.value, s.unit, s.step_si, wu)}
              {p.estimated && <span className="muted small"> (estimado)</span>}
            </td>
            <td className="small">
              {i === 0 ? "—" : p.in_decline ? "empeora" : "no empeora"}
              {p.verdict && i > 0 && <span className="muted"> · {VERDICT_SHORT[p.verdict]}</span>}
            </td>
            {props.conditions && (
              <td className="small">{p.conditions ? conditionsText({ timing_method: null, conditions: p.conditions }) : "sin condiciones anotadas"}</td>
            )}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Recovery(props: { e: RecoveryEvidence; wu: WeightUnit }) {
  const { e, wu } = props;
  return (
    <>
      {e.series.map((s) => (
        <section key={s.key} className="rec-series" aria-label={seriesTitle(s)}>
          <HistoryChart title={seriesTitle(s)} points={toPoints(s)} unit={s.unit} step={s.step_si} weightUnit={wu} />
          <SeriesTable s={s} wu={wu} />
          {s.threshold_source && <p className="muted small">Error de medición: {s.threshold_source}</p>}
        </section>
      ))}
      <table className="report-table">
        <caption className="muted small">Sesiones cerradas de los últimos 14 días</caption>
        <thead>
          <tr>
            <th scope="col">Fecha</th>
            <th scope="col">Series</th>
            <th scope="col">RIR medio (objetivo)</th>
            <th scope="col">Días desde la anterior</th>
            <th scope="col">Descanso entre series</th>
            <th scope="col">Molestias anotadas</th>
          </tr>
        </thead>
        <tbody>
          {e.sessions.length === 0 ? (
            <tr>
              <td colSpan={6} className="muted">
                Sin sesiones cerradas en esos días.
              </td>
            </tr>
          ) : (
            e.sessions.map((s) => (
              <tr key={s.session_id}>
                <th scope="row">
                  {fmtDay(s.on)}
                  {s.cancelled && <span className="muted small"> (cancelada)</span>}
                </th>
                <td>{s.working_sets}</td>
                <td>
                  {s.avg_rir === null ? "—" : formatNumber(s.avg_rir)}
                  {s.avg_rir_target !== null && <span className="muted"> ({formatNumber(s.avg_rir_target)})</span>}
                </td>
                <td>{s.rest_days_before === null ? "—" : String(s.rest_days_before)}</td>
                <td>{s.avg_rest_s === null ? "sin registrar" : `${formatNumber(Math.round(s.avg_rest_s))} s`}</td>
                <td>{s.pain_reported ? "sí" : "no"}</td>
              </tr>
            ))
          )}
        </tbody>
      </table>
      <p className="small">{RECOVERY_NOTE}</p>
    </>
  );
}

function Sides(props: { e: SideEvidence; wu: WeightUnit }) {
  const { e, wu } = props;
  const v = (x: number) => valueText(x, e.unit, e.step_si, wu);
  return (
    <>
      <table className="report-table">
        <thead>
          <tr>
            <th scope="col">Fecha</th>
            <th scope="col">Derecho</th>
            <th scope="col">Izquierdo</th>
            <th scope="col">Diferencia</th>
          </tr>
        </thead>
        <tbody>
          {e.pairs.map((p) => (
            <tr key={p.on}>
              <th scope="row">{fmtDay(p.on)}</th>
              <td>{v(p.right)}</td>
              <td>{v(p.left)}</td>
              <td>
                diferencia {v(p.diff_abs)} ({p.diff_pct} %)
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="small">
        {e.diff_trend ? `Con ${plural(e.pairs.length, "resultado", "resultados")}: ${DIFF_TREND_LABELS[e.diff_trend]}.` : "Tendencia de la diferencia: hacen falta 3 resultados con ambos lados."}{" "}
        Último resultado: {VERDICT_SHORT[e.verdict]}
        {e.threshold_source && ` (${e.threshold_source}; comparado con el error test-retest del test, que se mide en un solo lado)`}.
      </p>
      <p className="small banner banner-warn">{SIDES_WARNING}</p>
    </>
  );
}

function stepText(n: NextStep, e: GoalEvidence, wu: WeightUnit): string {
  const crit = (v: number | null) =>
    v === null ? "" : n.criterion_kind === "seconds" ? ` de ${formatNumber(v)} s` : n.criterion_kind === "reps" ? ` de ${formatNumber(v)} rep.` : "";
  const goalValue = (v: number | null) => (v === null || !e.unit ? "" : valueText(v, e.unit, e.step_si ?? undefined, wu));
  switch (n.kind) {
    case "next-stage":
      return `Siguiente etapa: ${n.stage_name ?? "—"}${crit(n.value)}.`;
    case "next-milestone":
      return `Siguiente hito: ${goalValue(n.value)}.`;
    case "intermediate":
      return n.criterion_kind
        ? `Escalón intermedio${crit(n.value)} antes de «${n.stage_name ?? "la etapa pendiente"}» (punto medio entre tu mejor intento y el criterio; criterio de producto, sin fuente).`
        : `Paso intermedio: ${goalValue(n.value)} (punto medio entre tu valor actual y el objetivo; criterio de producto, sin fuente).`;
  }
}

function Goal(props: { e: GoalEvidence; wu: WeightUnit }) {
  const { e, wu } = props;
  const v = (x: number | null) => (x === null || !e.unit ? "—" : valueText(x, e.unit, e.step_si ?? undefined, wu));
  return (
    <>
      <p className="small">
        Creado el {fmtDay(e.created_on)}. Último progreso: {e.last_progress_on ? fmtDay(e.last_progress_on) : "ninguno registrado"}.{" "}
        {e.entries_in_window === 0 ? "Sin intentos registrados desde" : `${plural(e.entries_in_window, "registro", "registros")} desde`} el {fmtDay(e.window_from)}.
      </p>
      {e.stages.length > 0 && (
        <ol className="small">
          {e.stages.map((s) => (
            <li key={s.position}>
              {s.name}
              {s.criterion_value !== null && ` (${formatNumber(s.criterion_value)} ${s.criterion_kind === "reps" ? "rep." : "s"})`}
              {" · "}
              {s.reached_on ? `lograda el ${fmtDay(s.reached_on)}` : "pendiente"}
            </li>
          ))}
        </ol>
      )}
      {(e.best_value !== null || e.current_si !== null) && (
        <p className="small">
          {e.best_value !== null && <>Mejor valor: {e.kind === "skill" ? formatNumber(e.best_value) : v(e.best_value)}. </>}
          {e.current_si !== null && <>Actual: {v(e.current_si)}. </>}
          {e.target_si !== null && <>Objetivo: {v(e.target_si)}.</>}
        </p>
      )}
      {e.next_step && <p className="small">{stepText(e.next_step, e, wu)}</p>}
    </>
  );
}

function Power(props: { e: PowerEvidence; wu: WeightUnit }) {
  const { e, wu } = props;
  return (
    <>
      <HistoryChart title={seriesTitle(e.series)} points={toPoints(e.series)} unit={e.series.unit} step={e.series.step_si} weightUnit={wu} />
      <SeriesTable s={e.series} wu={wu} conditions />
      {e.series.threshold_source && <p className="muted small">Error de medición: {e.series.threshold_source}</p>}
      {e.strength.length > 0 && (
        <div className="small">
          <p>En las mismas fechas, tu 1RM estimado de entrenamiento:</p>
          <ul>
            {e.strength.map((s) => (
              <li key={s.exercise_id}>
                {s.name}: {valueText(s.first_kg, "kg", undefined, wu)} → {valueText(s.last_kg, "kg", undefined, wu)} (
                {s.change === "improved" ? "mejora" : "se mantiene"})
              </li>
            ))}
          </ul>
        </div>
      )}
      <p className="small banner banner-warn">{POWER_WARNING}</p>
    </>
  );
}

export function EvidenceView(props: { rec: RuleRecommendation; wu: WeightUnit }) {
  const e = props.rec.evidence;
  const wu = props.wu;
  switch (e.rule) {
    case "exercise-stagnation":
      return <Stagnation e={e} wu={wu} />;
    case "volume-deficit":
      return <Volume e={e} />;
    case "recovery-decline":
      return <Recovery e={e} wu={wu} />;
    case "side-difference":
      return <Sides e={e} wu={wu} />;
    case "goal-stalled":
      return <Goal e={e} wu={wu} />;
    case "power-decline":
      return <Power e={e} wu={wu} />;
  }
}
