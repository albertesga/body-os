import { useState } from "react";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import { EVIDENCE_LABELS, STAT_LABELS } from "../assessment/labels";
import { HistoryChart } from "./HistoryChart";
import {
  TARGET_STATE_LABELS,
  VERDICT_SHORT,
  cardTitle,
  classLabel,
  fmt,
  fmtDay,
  fmtDelta,
  fmtPct,
  isTraining,
} from "./labels";
import { TargetForm } from "./TargetForm";

const TRAINING_VERDICT = "entrenamiento: sin dato de fiabilidad; no se sabe si supera la variabilidad normal";

function verdictText(c: MetricCard, v: MetricCard["verdict"]): string {
  if (isTraining(c)) return TRAINING_VERDICT;
  const t = c.threshold;
  const base = VERDICT_SHORT[v];
  if (!t || v === "unknown") return base;
  const src = c.threshold_source ? `; ${c.threshold_source}` : "";
  return `${base} (${STAT_LABELS[t.statistic]}${src}; población del estudio: ${t.population})`;
}

function TargetLine({ c }: { c: MetricCard }) {
  const t = c.target;
  if (!t) return <>Sin objetivo</>;
  return (
    <>
      {fmt(t.target.value_si, c.display_unit, c.display_step_si)}
      {t.target.due_date ? ` · ${fmtDay(t.target.due_date)}` : ""} · {TARGET_STATE_LABELS[t.state]}
      {t.progress_pct !== null && t.state !== "reached" ? ` (${t.progress_pct} % del camino)` : ""}
    </>
  );
}

export function MetricCardView(props: {
  card: MetricCard;
  expanded: boolean;
  onToggle: () => void;
  today: string;
  onChanged: () => void;
}) {
  const c = props.card;
  const tr = isTraining(c);
  const step = c.display_step_si;
  const [editing, setEditing] = useState(false);
  const title = cardTitle(c);
  const tag = tr ? "entrenamiento · estimación" : EVIDENCE_LABELS[c.evidence_class].toLowerCase();
  return (
    <article className="perf-card" id={`card-${c.key}`} data-expanded={props.expanded || undefined} data-class={c.classification}>
      <button type="button" className="perf-card-head" aria-expanded={props.expanded} onClick={props.onToggle}>
        <span className="perf-card-title">
          {title}
          <span className="tag">{tag}</span>
        </span>
        <span className="perf-card-value">
          {c.current ? fmt(c.current.value, c.display_unit, step) : "—"}
          {c.change && (
            <span className="muted small">
              {" "}
              {fmtDelta(c.change.abs, c.display_unit, step)}
              {c.change.pct !== null ? ` (${fmtPct(c.change.pct)})` : ""}
            </span>
          )}
        </span>
        <span className="perf-card-class small">
          {classLabel(c)}
          {tr && c.trend?.recent_best != null && c.trend.earlier_best != null ? " · 3 últimos registros frente a antes" : ""}
        </span>
        <HistoryChart title={title} points={c.points} unit={c.display_unit} step={step} compact />
      </button>
      {props.expanded && (
        <div className="perf-card-body">
          <dl className="metric-facts">
            <div>
              <dt>Valor actual</dt>
              <dd>{c.current ? `${fmt(c.current.value, c.display_unit, step)} · ${fmtDay(c.current.on)}` : "Sin dato en el periodo"}</dd>
            </div>
            <div>
              <dt>Valor anterior</dt>
              <dd>{c.previous ? `${fmt(c.previous.value, c.display_unit, step)} · ${fmtDay(c.previous.on)}` : "—"}</dd>
            </div>
            <div>
              <dt>{tr ? "Cambio (última sesión frente a la anterior)" : "Cambio"}</dt>
              <dd>
                {c.change
                  ? `${fmtDelta(c.change.abs, c.display_unit, step)}${c.change.pct !== null ? ` · ${fmtPct(c.change.pct)}` : ""}`
                  : "—"}
              </dd>
            </div>
            <div>
              <dt>Mejor marca</dt>
              <dd>
                {c.direction === "neutral"
                  ? "No aplica (sin sentido de mejora)"
                  : c.best
                    ? `${fmt(c.best.value, c.display_unit, step)} · ${fmtDay(c.best.on)}`
                    : "—"}
              </dd>
            </div>
            <div>
              <dt>Objetivo</dt>
              <dd>
                <TargetLine c={c} />{" "}
                <button type="button" className="link-text" onClick={() => setEditing((e) => !e)}>
                  {c.target ? "Cambiar" : "Fijar objetivo"}
                </button>
              </dd>
            </div>
            {c.period_compare && (
              <div>
                <dt>Periodo anterior → actual</dt>
                <dd>
                  {c.period_compare.previous ? fmt(c.period_compare.previous.value, c.display_unit, step) : "sin dato"} →{" "}
                  {c.period_compare.current ? fmt(c.period_compare.current.value, c.display_unit, step) : "sin dato"}
                  {c.period_compare.diff !== null
                    ? ` (${fmtDelta(c.period_compare.diff, c.display_unit, step)} · ${verdictText(c, c.period_compare.verdict)})`
                    : ""}
                </dd>
              </div>
            )}
          </dl>
          {c.change && <p className="small verdict">Último cambio: {verdictText(c, c.verdict)}.</p>}
          {tr && c.trend && (
            <p className="small muted">
              {c.trend.sessions} registros con 1RM estimado en el periodo
              {c.trend.recent_best !== null && c.trend.earlier_best !== null
                ? ` · mejor de las 3 últimas ${fmt(c.trend.recent_best, "kg", step)} frente a ${fmt(c.trend.earlier_best, "kg", step)} antes`
                : " · hacen falta 4 para valorar la tendencia"}
              . Solo se compara con el mismo ejercicio.
            </p>
          )}
          {c.other_sources_excluded && <p className="small muted">Hay resultados con otro origen o método de medida (por ejemplo, otro cronometraje) que no se mezclan en esta serie.</p>}
          {editing && (
            <TargetForm
              card={c}
              today={props.today}
              onCancel={() => setEditing(false)}
              onSaved={() => {
                setEditing(false);
                props.onChanged();
              }}
            />
          )}
          <HistoryChart title={title} points={c.points} unit={c.display_unit} target={c.target?.target.value_si ?? null} step={step} />
        </div>
      )}
    </article>
  );
}
