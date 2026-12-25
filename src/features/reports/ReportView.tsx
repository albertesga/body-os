import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Assessed } from "../../ipc/bindings/Assessed";
import type { GoalRow } from "../../ipc/bindings/GoalRow";
import type { MetricSection } from "../../ipc/bindings/MetricSection";
import type { ReliabilityStatistic } from "../../ipc/bindings/ReliabilityStatistic";
import type { Report } from "../../ipc/bindings/Report";
import type { ReportSeries } from "../../ipc/bindings/ReportSeries";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { BodyFigure } from "../../shared/BodyFigure";
import { formatNumber } from "../../shared/units";
import { EVIDENCE_LABELS, formatDay } from "../assessment/labels";
import { BodyMap } from "../body-map/BodyMap";
import { HistoryChart } from "../dashboard/HistoryChart";
import { ACTIVITY_LABELS, MAP_LEGEND_NOTE, TARGET_STATE_LABELS, TREND_LABELS } from "../dashboard/labels";
import { ProgressBar } from "../goals/GoalDetailView";
import { STATUS_LABELS as GOAL_STATUS_LABELS } from "../goals/labels";
import {
  PRIORITY_RULES,
  STATUS_SYMBOL,
  SUMMARY_GROUPS,
  deltaText,
  durationText,
  keyLabel,
  monthShort,
  pctText,
  referenceText,
  seriesTitle,
  statusKey,
  statusText,
  valueText,
} from "./labels";

const noop = () => {};

/** An MDC95 not published as such is derived (×1,96·√2) and says from what. */
const DERIVED_FROM: Record<ReliabilityStatistic, string> = {
  mdc95: "",
  sem: " derivado del SEM",
  "cv-percent": " derivado del CV",
  "typical-error": " derivado del error típico",
  icc: " derivado",
  mdc90: " derivado",
};
const EMPTY_SET: ReadonlySet<string> = new Set();

/** Status as text plus a symbol: readable without colour. */
export function StatusTag(props: { a: Assessed }) {
  const k = statusKey(props.a);
  return (
    <span className="rstatus" data-status={k}>
      <span aria-hidden="true">{STATUS_SYMBOL[k]} </span>
      {statusText(props.a)}
    </span>
  );
}

function SeriesBlock(props: { s: ReportSeries; wu: WeightUnit; annual: boolean }) {
  const { s, wu } = props;
  const m = s.meta;
  const fmt = (si: number | null | undefined) => valueText(si, m.unit, m.display_step_si, wu);
  const notes: string[] = [m.source === "training" ? "Entrenamiento · 1RM estimado (Epley)" : `Evaluación · ${EVIDENCE_LABELS[m.evidence_class].toLowerCase()}`];
  if (m.threshold) {
    const t = m.threshold;
    const size = t.relative ? `${formatNumber(Math.round(t.mdc95 * 10) / 10)} % del valor` : fmt(t.mdc95);
    const src = m.threshold_source ? ` (${m.threshold_source}; ${t.population})` : "";
    notes.push(`Error de medición: MDC95 ${size}${DERIVED_FROM[t.statistic]}${src}`);
  } else notes.push("Sin dato de fiabilidad verificado");
  if (m.other_sources_excluded) notes.push("Hay resultados de otro origen o método que no se mezclan aquí");
  if (m.target_si !== null) notes.push(`Objetivo ${fmt(m.target_si)}${m.target_due ? ` para el ${formatDay(m.target_due)}` : ""}`);
  const title = seriesTitle(m);
  return (
    <article className="report-series" aria-label={title}>
      <header className="report-series-head">
        <h5>{title}</h5>
        <span className="report-series-value">
          {fmt(s.value?.value)}
          {s.value && <span className="muted small"> · {formatDay(s.value.on)}</span>}
        </span>
      </header>
      <p className="muted small">{notes.join(" · ")}</p>
      {s.points.length > 1 ? (
        <HistoryChart title={title} points={s.points} unit={m.unit} step={m.display_step_si} target={m.target_si} weightUnit={wu} />
      ) : (
        <p className="muted small">{s.points.length === 1 ? "Un solo registro: sin línea de evolución." : ""}</p>
      )}
      {props.annual && s.monthly_values.some((v) => v.point) && (
        <p className="small">
          <span className="muted">Valor por mes: </span>
          {s.monthly_values
            .filter((v) => v.point)
            .map((v) => `${monthShort(v.month)} ${fmt(v.point!.value)}`)
            .join(" · ")}
        </p>
      )}
      <table className="report-table">
        <caption className="sr-only">Comparaciones de {title}</caption>
        <thead>
          <tr>
            <th scope="col">Referencia</th>
            <th scope="col">Fecha</th>
            <th scope="col">Valor</th>
            <th scope="col">Cambio</th>
            <th scope="col">%</th>
            <th scope="col">Estado</th>
          </tr>
        </thead>
        <tbody>
          {s.comparisons.map((c) => (
            <tr key={c.reference}>
              <th scope="row">{referenceText(c.reference, c.label)}</th>
              <td>{c.point ? formatDay(c.point.on) : "—"}</td>
              <td>{c.point ? fmt(c.point.value) : "—"}</td>
              <td>{deltaText(c.assessed.abs, m.unit, m.display_step_si, wu)}</td>
              <td>{m.unit === "level" ? "—" : pctText(c.assessed.pct)}</td>
              <td>
                <StatusTag a={c.assessed} />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {s.trend && (
        <p className="small">
          Inicio → final del año ({s.points_in_period} {s.points_in_period === 1 ? "medida" : "medidas"}): <StatusTag a={s.trend} />
        </p>
      )}
    </article>
  );
}

function SectionMetrics(props: { sec: MetricSection; wu: WeightUnit; annual: boolean }) {
  if (!props.sec.subsections.some((s) => s.series.length > 0) && props.sec.subsections.every((s) => s.in_catalog))
    return (
      <p className="muted report-empty">
        {props.sec.id === "muscular" ? "Sin resultados de evaluación de esta sección" : "Sin datos"} en este {props.annual ? "año" : "mes"}.
      </p>
    );
  return (
    <>
      {props.sec.subsections.map((sub) => (
        <section key={sub.id} className="report-sub" aria-label={sub.name}>
          <h4>{sub.name}</h4>
          {!sub.in_catalog ? (
            <p className="muted small report-empty">Sin métrica en el catálogo. Puedes crear una métrica propia en Medirte.</p>
          ) : sub.series.length === 0 ? (
            <p className="muted small report-empty">Sin datos en este periodo.</p>
          ) : (
            sub.series.map((s) => <SeriesBlock key={s.meta.key} s={s} wu={props.wu} annual={props.annual} />)
          )}
        </section>
      ))}
    </>
  );
}

function MuscleMap(props: { r: Report }) {
  const [catalog, setCatalog] = useState<AnatomyCatalog>();
  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, () => setCatalog(undefined));
  }, []);
  const regions = useMemo(() => new Map((catalog?.regions ?? []).map((x) => [x.id, x] as const)), [catalog]);
  const performance = useMemo(() => new Map(props.r.regions.map((x) => [x.region_id, x] as const)), [props.r]);
  if (!catalog) return null;
  return (
    <figure className="report-map" aria-label="Mapa del periodo">
      {/* Read-only picture: the table below carries the same data for assistive tech. */}
      <div className="report-map-views" inert>
        {(["anterior", "posterior"] as const).map((v) => (
          <BodyMap
            key={v}
            view={v}
            regions={regions}
            selected={EMPTY_SET}
            activeId={null}
            showDeep={false}
            performance={performance}
            zoom={1}
            onActivate={noop}
            onHover={noop}
            onFocusRegion={noop}
            onBlurRegion={noop}
          />
        ))}
      </div>
      <figcaption className="map-legend" role="note">
        {(["unselected", "selected-untrained", "trained", "assessed"] as const).map((a) => (
          <span key={a} className="legend-item">
            <span className={`swatch swatch-activity-${a}`} aria-hidden="true" /> {ACTIVITY_LABELS[a]}
          </span>
        ))}
        {(["improving", "stalled", "insufficient"] as const).map((t) => (
          <span key={t} className="legend-item">
            <span className={`swatch swatch-trend-${t}`} aria-hidden="true" /> {TREND_LABELS[t]}
          </span>
        ))}
        <span className="muted">{MAP_LEGEND_NOTE} La trama indica la tendencia del 1RM estimado del ejercicio de referencia (≥ 4 registros).</span>
      </figcaption>
    </figure>
  );
}

function goalProgress(g: GoalRow, wu: WeightUnit): string {
  if (g.kind === "skill") return g.stages_total !== null ? `${g.stages_reached ?? 0} de ${g.stages_total} etapas` : "—";
  const f = (si: number) => (g.display_unit ? valueText(si, g.display_unit, g.display_step_si ?? 0, wu) : formatNumber(si));
  if (g.target_si === null) return "—";
  if (g.current_si === null) return `Sin valor actual · objetivo ${f(g.target_si)}`;
  return `${g.start_si !== null ? `${f(g.start_si)} → ` : ""}${f(g.current_si)} → objetivo ${f(g.target_si)}`;
}

function GoalItem(props: { g: GoalRow; wu: WeightUnit }) {
  const { g } = props;
  const detail: string[] = [];
  if (g.completed_in_period && g.completed_at) detail.push(`Completado el ${formatDay(g.completed_at)}`);
  if (g.attempts_in_period > 0) detail.push(`${g.attempts_in_period} intentos en el periodo (${g.successful_attempts_in_period} con éxito)`);
  if (g.stages_reached_in_period.length > 0) detail.push(`Etapas alcanzadas: ${g.stages_reached_in_period.join(", ")}`);
  if (g.due_date) detail.push(`Fecha objetivo: ${formatDay(g.due_date)}`);
  return (
    <li className="report-goal">
      <div className="report-goal-head">
        <strong>{g.title}</strong>
        <span className="tag" data-status={g.status}>
          {GOAL_STATUS_LABELS[g.status]}
        </span>
      </div>
      <ProgressBar pct={g.progress_pct} label={`Progreso de ${g.title}`} />
      <p className="small">
        {goalProgress(g, props.wu)}
        {g.kind !== "skill" && <span className="muted"> · {TARGET_STATE_LABELS[g.state]}</span>}
      </p>
      {detail.length > 0 && <p className="muted small">{detail.join(" · ")}</p>}
    </li>
  );
}

/** Best marks no larger than the error of their test. */
const withinError = (r: Report) => r.records.filter((x) => x.assessed.status === "possibly-not-significant").length;

/** The report in one look: what was done and which muscles, from the same snapshot. */
function Glance(props: { r: Report }) {
  const { summary, regions } = props.r;
  const within = withinError(props.r);
  const active = regions.filter((x) => x.activity === "trained" || x.activity === "assessed");
  const facts: [number | string, string][] = [
    [summary.training.sessions, summary.training.sessions === 1 ? "entrenamiento" : "entrenamientos"],
    [durationText(summary.training.duration_s), "de tiempo registrado"],
    [summary.training.working_sets, summary.training.working_sets === 1 ? "serie de trabajo" : "series de trabajo"],
    [summary.records, `${summary.records === 1 ? "marca personal" : "marcas personales"}${within > 0 ? ` (${within} dentro del error de medición)` : ""}`],
  ];
  return (
    <section className="report-glance" aria-label="Un vistazo">
      <dl>
        {facts.map(([value, label]) => (
          <div key={label}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
      <div className="report-figure">
        <BodyFigure painted={active} idle={regions} label={active.length > 0 ? "Músculos entrenados o medidos en el periodo" : "Ningún músculo entrenado ni medido en el periodo"} />
        <p>{active.length > 0 ? "En color, lo que entrenaste o mediste." : "Sin músculos entrenados ni medidos en este periodo."}</p>
      </div>
    </section>
  );
}

/** The stored snapshot, laid out in the same order as the PDF. Nothing here is
 * recomputed: values, statuses and texts come from the report as generated. */
export function ReportView(props: { report: Report }) {
  const r = props.report;
  const [openIds, setOpenIds] = useState<ReadonlySet<string>>(EMPTY_SET);
  const annual = r.kind === "annual";
  const wu = r.weight_unit;
  const sections: { id: string; title: string; body: ReactNode }[] = [];
  const t = r.summary.training;
  const within = withinError(r);
  sections.push({
    id: "summary",
    title: annual ? "Resumen del año" : "Resumen del mes",
    body: (
      <div className="report-summary">
        <dl className="summary-marks">
          <div>
            <dt>Entrenamientos completados</dt>
            <dd>{t.sessions}</dd>
          </div>
          <div>
            <dt>Tiempo registrado</dt>
            <dd>{durationText(t.duration_s)}</dd>
          </div>
          <div>
            <dt>Series de trabajo</dt>
            <dd>{t.working_sets}</dd>
          </div>
          <div>
            <dt>Cancelados</dt>
            <dd>{t.cancelled}</dd>
          </div>
          <div>
            <dt>Sesiones planificadas completadas</dt>
            <dd>
              {r.summary.completed_planned} de {r.summary.planned}
            </dd>
          </div>
          <div>
            <dt>Resultados de evaluación</dt>
            <dd>{r.summary.results}</dd>
          </div>
          <div>
            <dt>Marcas personales</dt>
            <dd>
              {r.summary.records}
              {within > 0 && <span className="muted small"> ({within} dentro del error)</span>}
            </dd>
          </div>
          <div>
            <dt>Objetivos completados</dt>
            <dd>{r.summary.goals_completed}</dd>
          </div>
        </dl>
        <section className="summary-list" aria-label="Cambios">
          <h4>Cambios frente {annual ? "al año anterior" : "al mes anterior"}</h4>
          {r.summary.changes.length === 0 ? (
            <p className="muted small">Sin series con valor en el periodo.</p>
          ) : (
            SUMMARY_GROUPS.map((k) => {
              const items = r.summary.changes.filter((c) => statusKey(c.assessed) === k);
              if (items.length === 0) return null;
              return (
                <p key={k} className="small">
                  <span className="rstatus" data-status={k}>
                    <span aria-hidden="true">{STATUS_SYMBOL[k]} </span>
                    {keyLabel(k)}
                  </span>{" "}
                  {items
                    .map((c) => `${c.name}${(c.assessed.status === "improved" || c.assessed.status === "worsened") && !c.assessed.reliability_known ? " (sin dato de fiabilidad)" : ""}`)
                    .join(", ")}
                </p>
              );
            })
          )}
        </section>
      </div>
    ),
  });
  sections.push({
    id: "training",
    title: annual ? "Entrenamiento acumulado" : "Entrenamientos realizados",
    body: annual ? (
      <table className="report-table">
        <thead>
          <tr>
            <th scope="col">Mes</th>
            <th scope="col">Sesiones</th>
            <th scope="col">Tiempo</th>
            <th scope="col">Series</th>
            <th scope="col">Planificadas completadas</th>
          </tr>
        </thead>
        <tbody>
          {r.months.map((m) => (
            <tr key={m.month}>
              <th scope="row">{monthShort(m.month)}</th>
              <td>{m.totals.sessions}</td>
              <td>{durationText(m.totals.duration_s)}</td>
              <td>{m.totals.working_sets}</td>
              <td>{m.planned === 0 ? "Sin plan" : `${m.completed} de ${m.planned}`}</td>
            </tr>
          ))}
        </tbody>
      </table>
    ) : r.sessions.length === 0 ? (
      <p className="muted report-empty">Sin entrenamientos registrados en este mes.</p>
    ) : (
      <>
        <table className="report-table">
          <thead>
            <tr>
              <th scope="col">Fecha</th>
              <th scope="col">Sesión</th>
              <th scope="col">Duración</th>
              <th scope="col">Series</th>
              <th scope="col">Ejercicios</th>
            </tr>
          </thead>
          <tbody>
            {r.sessions.map((s) => (
              <tr key={s.session_id}>
                <th scope="row">{formatDay(s.on)}</th>
                <td>
                  {s.title}
                  {s.status === "cancelled" ? " (cancelado)" : ""}
                </td>
                <td>{s.duration_s === null ? "—" : durationText(s.duration_s)}</td>
                <td>{s.working_sets}</td>
                <td>{s.exercises.join(", ")}</td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="muted small">Series: series de trabajo completadas, sin calentamiento. El tonelaje no se suma entre ejercicios distintos.</p>
      </>
    ),
  });
  if (!annual)
    sections.push({
      id: "adherence",
      title: "Adherencia semanal",
      body: (
        <>
          <table className="report-table">
            <thead>
              <tr>
                <th scope="col">Semana</th>
                <th scope="col">Sesiones planificadas</th>
                <th scope="col">Proporción</th>
              </tr>
            </thead>
            <tbody>
              {r.adherence.map((w) => {
                const parts: string[] = [];
                if (!w.no_plan && w.planned > 0) parts.push(`${w.completed} de ${w.planned} completadas`);
                if (w.skipped > 0) parts.push(`${w.skipped} omitidas`);
                if (w.upcoming > 0) parts.push(`${w.upcoming} pendientes`);
                const pct = w.planned > 0 ? Math.round((w.completed / w.planned) * 100) : null;
                return (
                  <tr key={w.from}>
                    <th scope="row">
                      {formatDay(w.from)} – {formatDay(w.to)}
                    </th>
                    <td>{w.no_plan ? "Sin plan" : parts.join(" · ") || "—"}</td>
                    <td>{pct === null ? "—" : <ProgressBar pct={pct} label={`Adherencia semana ${formatDay(w.from)}`} />}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          <p className="muted small">
            Semanas de lunes a domingo, contando solo los días del mes. Una semana sin sesiones planificadas es «Sin plan», no 0 %. Las sesiones
            posteriores a la fecha de los datos son pendientes.
          </p>
        </>
      ),
    });
  for (const sec of r.sections) {
    const body =
      sec.id === "muscular" ? (
        <>
          <MuscleMap r={r} />
          {r.muscles.length > 0 && (
            <table className="report-table">
              <thead>
                <tr>
                  <th scope="col">Región</th>
                  <th scope="col">Series directas</th>
                  <th scope="col">Indirectas</th>
                  <th scope="col">Actividad</th>
                  <th scope="col">Tendencia de fuerza</th>
                </tr>
              </thead>
              <tbody>
                {r.muscles.map((m) => (
                  <tr key={m.region_id}>
                    <th scope="row">{m.name}</th>
                    <td>{m.direct_sets}</td>
                    <td>{m.indirect_sets}</td>
                    <td>{ACTIVITY_LABELS[m.activity]}</td>
                    <td>{m.trend ? TREND_LABELS[m.trend] : "—"}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <SectionMetrics sec={sec} wu={wu} annual={annual} />
        </>
      ) : (
        <SectionMetrics sec={sec} wu={wu} annual={annual} />
      );
    sections.push({ id: sec.id, title: sec.title, body });
  }
  sections.push({
    id: "goals",
    title: annual ? "Objetivos completados y pendientes" : "Objetivos y retos",
    body:
      r.goals.length === 0 ? (
        <p className="muted report-empty">Sin objetivos.</p>
      ) : (
        <>
          <ul className="report-goals">
            {r.goals.map((g) => (
              <GoalItem key={g.goal_id} g={g} wu={wu} />
            ))}
          </ul>
          <p className="muted small">Estado y progreso a la fecha de generación; intentos, etapas y fechas de completado, del periodo.</p>
        </>
      ),
  });
  sections.push({
    id: "records",
    title: annual ? "Mejores resultados" : "Marcas personales",
    body:
      r.records.length === 0 ? (
        <p className="muted report-empty">Sin marcas nuevas en el periodo.</p>
      ) : (
        <>
          <table className="report-table">
            <thead>
              <tr>
                <th scope="col">Serie</th>
                <th scope="col">Marca</th>
                <th scope="col">Marca anterior</th>
                <th scope="col">Estado</th>
              </tr>
            </thead>
            <tbody>
              {r.records.map((x) => (
                <tr key={x.series_key}>
                  <th scope="row">
                    {seriesTitle(x)}
                    {x.source === "training" ? " · 1RM estimado" : ""}
                  </th>
                  <td>
                    {valueText(x.value.value, x.unit, x.display_step_si, wu)} ({formatDay(x.value.on)})
                  </td>
                  <td>
                    {valueText(x.previous_best.value, x.unit, x.display_step_si, wu)} ({formatDay(x.previous_best.on)})
                  </td>
                  <td>
                    <StatusTag a={x.assessed} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted small">Una primera medida no cuenta como marca. Una marca dentro del error de medición se indica como posiblemente no significativa.</p>
        </>
      ),
  });
  sections.push({
    id: "missing",
    title: "Métricas que faltan por medir",
    body:
      r.missing.length === 0 ? (
        <p className="muted report-empty">Todas las métricas vigentes tienen al menos un resultado en el periodo.</p>
      ) : (
        <ul className="report-missing small">
          {r.missing.map((m, i) => (
            <li key={`${m.metric_id ?? m.subdimension_name}-${m.side}-${i}`}>
              <strong>{m.subdimension_name}</strong>: {m.metric_id === null ? "sin métrica en el catálogo" : seriesTitle(m)}
              {m.last_on && <span className="muted"> · último {formatDay(m.last_on)}</span>}
            </li>
          ))}
        </ul>
      ),
  });
  sections.push({
    id: "priorities",
    title: "Próximas prioridades",
    body: (
      <>
        <p className="muted small">Solo hechos derivados de tus datos, cada uno con su regla. No son consejos de entrenamiento.</p>
        {r.priorities.length === 0 ? (
          <p className="muted report-empty">Sin prioridades derivadas de tus datos.</p>
        ) : (
          <ul className="report-priorities">
            {r.priorities.map((p, i) => (
              <li key={`${p.rule}-${p.reference ?? p.subject}-${i}`}>
                <strong>{p.subject}</strong>
                {p.date && <span className="muted"> · {formatDay(p.date)}</span>}
                {p.detail && <span className="muted"> · {p.detail}</span>}
                <span className="muted small report-rule">{PRIORITY_RULES[p.rule]}</span>
              </li>
            ))}
          </ul>
        )}
      </>
    ),
  });

  const allOpen = sections.every((x) => openIds.has(x.id));
  const toggle = (id: string, open: boolean) =>
    setOpenIds((prev) => {
      if (prev.has(id) === open) return prev;
      const next = new Set(prev);
      if (open) next.add(id);
      else next.delete(id);
      return next;
    });

  return (
    <div className="report-view">
      <Glance r={r} />
      <div className="page-head">
        <h2>El informe completo</h2>
        <button type="button" className="btn" onClick={() => setOpenIds(allOpen ? EMPTY_SET : new Set(sections.map((x) => x.id)))}>
          {allOpen ? "Plegar todo" : "Desplegar todo"}
        </button>
      </div>
      <div className="report-body">
        {sections.map((x, i) => (
          <section key={x.id} className="report-section" aria-labelledby={`report-${x.id}-title`}>
            <details open={openIds.has(x.id)} onToggle={(e) => toggle(x.id, e.currentTarget.open)}>
              <summary>
                <h3 id={`report-${x.id}-title`}>
                  {i + 1}. {x.title}
                </h3>
              </summary>
              {/* Only what is open is drawn: a full report is a very long page. */}
              {openIds.has(x.id) && <div className="report-section-body">{x.body}</div>}
            </details>
          </section>
        ))}
      </div>
      <p className="muted small">
        Sin nota global: cada métrica se compara solo consigo misma, con la misma fuente, lado y método. Plan OS no diagnostica ni sustituye a un
        profesional de la salud.
      </p>
    </div>
  );
}
