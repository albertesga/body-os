import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { MetricHistory } from "../../ipc/bindings/MetricHistory";
import type { ReadinessCheck } from "../../ipc/bindings/ReadinessCheck";
import type { RecordOutcome } from "../../ipc/bindings/RecordOutcome";
import type { ReliabilityStatistic } from "../../ipc/bindings/ReliabilityStatistic";
import { formatNumber } from "../../shared/units";
import { ComparisonTable } from "./ComparisonTable";
import {
  EVIDENCE_HINTS, EVIDENCE_LABELS, INTENSITY_LABELS, POPULATION_NOTE, READINESS_OUTCOME_LABELS, SIDE_LABELS, SOURCE_LABELS,
  STAT_LABELS, STOP_LABELS, SYMPTOM_BLOCK_TEXT, SYMPTOM_ITEMS, UNIT_LABELS, VALUE_KIND_LABELS, categoryLabel, conditionsText,
  formatDay, formatDiff, formatValue, shortCitation,
} from "./labels";
import { MetricChart } from "./MetricChart";
import type { MetricView } from "./model";
import { isVerified } from "./model";
import { ReadinessForm } from "./ReadinessForm";
import { ResultForm } from "./ResultForm";

type Mode =
  | { kind: "card" }
  | { kind: "readiness" }
  | { kind: "form"; supersedes: number | null; day?: string }
  | { kind: "saved"; outcome: RecordOutcome };

/** Statistics always listed, with "sin dato verificado" when missing. */
const MAIN_STATS: ReliabilityStatistic[] = ["typical-error", "cv-percent", "icc", "sem", "mdc95"];

const FREQ = { monthly: "mensual", quarterly: "trimestral" } as const;

function ReliabilityList(props: { view: MetricView; lib: AssessmentLibrary }) {
  const { view, lib } = props;
  const stats = [...MAIN_STATS, ...view.reliability.map((r) => r.statistic).filter((x) => !MAIN_STATS.includes(x))];
  return (
    <ul className="reliability">
      {[...new Set(stats)].map((stat) => {
        const rows = view.reliability.filter((r) => r.statistic === stat);
        if (rows.length === 0)
          return (
            <li key={stat}>
              <strong>{STAT_LABELS[stat]}</strong> <span className="muted">sin dato verificado</span>
            </li>
          );
        return rows.map((r, i) => {
          const ok = isVerified(lib, r.source_id);
          const unit = r.statistic === "icc" ? "" : r.statistic === "cv-percent" ? " %" : ` ${UNIT_LABELS[view.spec.display_unit]}`;
          const conv = (v: number) => (r.statistic === "icc" || r.statistic === "cv-percent" ? v : view.spec.display_unit === "cm" ? v * 100 : v);
          const val = r.value !== null ? formatNumber(conv(r.value)) : `${formatNumber(conv(r.low ?? 0))}–${formatNumber(conv(r.high ?? 0))}`;
          return (
            <li key={`${stat}-${i}`}>
              <strong>{STAT_LABELS[r.statistic]}</strong> {ok ? `${val}${unit}` : "pendiente de verificar"}
              {r.value === null && ok && " (rango: no sirve para el aviso de error)"}
              <span className="muted small"> · {r.population} · {r.protocol_note} · {shortCitation(lib.catalog.sources, r.source_id)}</span>
            </li>
          );
        });
      })}
      {view.reliability.length > 0 && <li className="muted small">{POPULATION_NOTE}</li>}
    </ul>
  );
}

/** Warm-up, rests and stop guidance, visible before registering a fatiguing test. */
function Preparation(props: { view: MetricView; stopText: string }) {
  const t = props.view.def?.text;
  if (props.view.spec.intensity === "non-fatiguing") return null;
  return (
    <section className="preparation" aria-label="Antes de empezar">
      <h3>Antes de empezar</h3>
      <dl className="metric-card">
        {t && (
          <>
            <dt>Calentamiento</dt><dd>{t.warmup}</dd>
            <dt>Descansos</dt><dd>{t.rest}</dd>
          </>
        )}
        <dt>Cuándo parar</dt>
        <dd>
          {props.stopText} <span className="muted small">(pauta de la app, sin referencia verificada)</span>
        </dd>
      </dl>
    </section>
  );
}

/** "diferencia 3 cm (derecho − izquierdo: +3 cm)": a plain difference, not a judgement. */
function sideDifferenceText(si: number, unit: MetricHistory["metric"]["display_unit"]): string {
  return `diferencia ${formatValue(Math.abs(si), unit)} (derecho − izquierdo: ${formatDiff(si, unit)})`;
}

export function MetricPanel(props: { lib: AssessmentLibrary; view: MetricView; today: string; onClose: () => void; onEdit?: () => void }) {
  const { lib, view, today } = props;
  const spec = view.spec;
  const [mode, setMode] = useState<Mode>({ kind: "card" });
  const [history, setHistory] = useState<MetricHistory>();
  const [readiness, setReadiness] = useState<ReadinessCheck | null>(null);
  const [bodyMass, setBodyMass] = useState<number | null>(null);
  const [error, setError] = useState<string>();
  const reload = () => api.getMetricHistory(spec.id).then(setHistory, (e) => setError(errorMessage(e)));
  useEffect(() => {
    void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spec.id]);
  useEffect(() => {
    if (!spec.extras.includes("body-mass")) return;
    api.getUserProfile().then((p) => setBodyMass(p?.body_mass_kg ?? null), () => setBodyMass(null));
  }, [spec.extras]);

  const startRecord = async (supersedes: number | null = null, day?: string) => {
    setError(undefined);
    // Corrections fix a typing error of a test already done: no new check.
    if (spec.intensity === "non-fatiguing" || supersedes !== null) return setMode({ kind: "form", supersedes, day });
    try {
      const c = await api.getReadinessCheck(today);
      setReadiness(c);
      if (spec.intensity === "max" && !c) return setMode({ kind: "readiness" });
      setMode({ kind: "form", supersedes: null });
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const symptoms = readiness?.flagged.some((i) => SYMPTOM_ITEMS.includes(i)) ?? false;
  const blocked =
    (spec.intensity === "max" && readiness?.outcome === "not-cleared") || (spec.intensity === "submax" && symptoms);
  const current = mode.kind === "saved" ? mode.outcome.measurement : null;
  const t = view.def?.text;
  const canRecord = !view.archived && !view.deprecated;

  return (
    <aside className="library-side metric-panel" aria-label={`Ficha de ${spec.name}`}>
      <div className="panel-head">
        <div>
          <p className="eyebrow">{categoryLabel(spec.category)}</p>
          <h2>{spec.name}</h2>
        </div>
        <button type="button" className="btn btn-ghost small" onClick={props.onClose}>Cerrar</button>
      </div>
      <p className="tags">
        <span className={`tag tag-class-${spec.evidence_class}`} title={EVIDENCE_HINTS[spec.evidence_class]}>{EVIDENCE_LABELS[spec.evidence_class]}</span>
        <span className="tag">Intensidad {INTENSITY_LABELS[spec.intensity].toLowerCase()}</span>
        <span className="tag">{UNIT_LABELS[spec.display_unit]}</span>
        {spec.per_side && <span className="tag">Derecho e izquierdo</span>}
        {view.archived && <span className="tag">Archivada</span>}
      </p>
      <p className="muted small">{EVIDENCE_HINTS[spec.evidence_class]}</p>
      {error && <p className="banner banner-error" role="alert">{error}</p>}

      {mode.kind === "readiness" && (
        <ReadinessForm
          today={today}
          stopText={lib.stop_text}
          onDone={(c) => {
            setReadiness(c);
            setMode(c.outcome === "not-cleared" ? { kind: "card" } : { kind: "form", supersedes: null });
          }}
        />
      )}
      {readiness && spec.intensity !== "non-fatiguing" && (spec.intensity === "max" || symptoms) && (
        <p className={`banner ${blocked ? "banner-error" : readiness.outcome === "caution" ? "banner-warn" : "banner-ok"}`} role="status">
          {spec.intensity === "submax" ? SYMPTOM_BLOCK_TEXT : READINESS_OUTCOME_LABELS[readiness.outcome]}
          {readiness.outcome === "not-cleared" && ` ${lib.referral_text}`}
        </p>
      )}
      {(mode.kind === "card" || mode.kind === "form") && !blocked && <Preparation view={view} stopText={lib.stop_text} />}
      {mode.kind === "form" && (!blocked || mode.supersedes !== null) && (
        <ResultForm
          spec={spec}
          today={today}
          supersedes={mode.supersedes}
          correctionDay={mode.day}
          defaultBodyMassKg={bodyMass}
          stopText={lib.stop_text}
          onCancel={() => setMode({ kind: "card" })}
          onSaved={(outcome) => {
            setMode({ kind: "saved", outcome });
            void reload();
          }}
        />
      )}
      {mode.kind === "saved" && (
        <section aria-label="Resultado guardado">
          <p className="banner banner-ok" role="status">Resultado guardado. No se puede modificar ni borrar; si hay un error, corrígelo.</p>
          {mode.outcome.referral && <p className="banner banner-error" role="alert">{mode.outcome.referral}</p>}
          {mode.outcome.measurement.sides.map((s) =>
            s.value === null && s.exclusion === "too-many-reps" ? (
              <p key={s.side} className="muted small">Sin e1RM: más de 10 repeticiones efectivas.</p>
            ) : null,
          )}
          {mode.outcome.measurement.side_difference !== null && (
            <p>Diferencia entre lados: {sideDifferenceText(mode.outcome.measurement.side_difference, spec.display_unit)}</p>
          )}
          <ComparisonTable
            comparison={mode.outcome.comparison}
            unit={spec.display_unit}
            threshold={history?.threshold ?? null}
            evidenceClass={spec.evidence_class}
            sources={lib.catalog.sources}
            current={current}
            measurements={history?.measurements ?? []}
          />
        </section>
      )}
      {mode.kind !== "form" && mode.kind !== "readiness" && canRecord && !blocked && (
        <button type="button" className="btn btn-primary" onClick={() => void startRecord()}>Registrar resultado</button>
      )}
      {props.onEdit && <button type="button" className="btn btn-ghost small" onClick={props.onEdit}>Editar métrica propia</button>}

      {mode.kind === "card" && (
        <dl className="metric-card">
          {t ? (
            <>
              <dt>Descripción</dt><dd>{t.description}</dd>
              <dt>Protocolo</dt><dd>{t.protocol}</dd>
              <dt>Método de medición</dt><dd>{t.method}</dd>
              <dt>Material</dt><dd>{t.equipment}</dd>
              <dt>Frecuencia</dt><dd>{FREQ[view.def!.default_frequency]} (por defecto de la app)</dd>
              {spec.intensity === "non-fatiguing" && <><dt>Calentamiento</dt><dd>{t.warmup}</dd></>}
              <dt>Intentos</dt><dd>{spec.attempts ? `${spec.attempts.min}–${spec.attempts.max}` : "1 valor"}</dd>
              {spec.intensity === "non-fatiguing" && <><dt>Descansos</dt><dd>{t.rest}</dd></>}
              <dt>Puntuación</dt><dd>{{ single: "Valor único", best: "Mejor intento válido", mean: "Media de intentos válidos", "best-and-mean": "Mejor y media" }[spec.scoring]}</dd>
              <dt>Limitaciones</dt><dd>{t.limitations}</dd>
              <dt>Evidencia</dt><dd>{t.evidence}</dd>
            </>
          ) : (
            <>
              <dt>Protocolo</dt><dd>{view.custom?.protocol ?? "Sin protocolo escrito"}</dd>
              <dt>Notas</dt><dd>{view.custom?.notes ?? "—"}</dd>
              <dt>Versión</dt><dd>{view.custom?.version}</dd>
            </>
          )}
          <dt>Calidad de la medición</dt>
          <dd><ReliabilityList view={view} lib={lib} /></dd>
          <dt>Fuentes</dt>
          <dd>
            {view.sources.length === 0 ? (
              <span className="muted">Sin fuente bibliográfica.</span>
            ) : (
              <ul className="sources">
                {view.sources.map((s) => (
                  <li key={s.id}>
                    <span className={`tag ${s.status === "verified" ? "tag-verified" : "tag-proposed"}`}>
                      {s.status === "verified" ? `V · verificada ${s.verified_on ?? ""}` : "C · pendiente de verificar"}
                    </span>{" "}
                    {s.authors}. {s.title}. <em>{s.container}</em>. {s.year}
                    {s.volume ? `;${s.volume}` : ""}{s.issue ? `(${s.issue})` : ""}{s.pages ? `:${s.pages}` : ""}.
                    {s.doi && ` doi:${s.doi}`}
                  </li>
                ))}
              </ul>
            )}
          </dd>
        </dl>
      )}

      {history && (
        <section aria-label="Historial de resultados">
          <h3>Historial</h3>
          {history.measurements.length === 0 ? (
            <p className="muted">Todavía no hay resultados.</p>
          ) : (
            <>
              <MetricChart measurements={history.measurements} unit={spec.display_unit} />
              {mode.kind === "card" && (
                <ComparisonTable
                  comparison={history.latest}
                  unit={spec.display_unit}
                  threshold={history.threshold}
                  evidenceClass={spec.evidence_class}
                  sources={lib.catalog.sources}
                  current={history.measurements.find((m) => m.superseded_by === null && m.sides.some((s) => s.value !== null)) ?? null}
                  measurements={history.measurements}
                />
              )}
              <ul className="history-list">
                {history.measurements.map((m) => (
                  <li key={m.id} className={`history-item${m.superseded_by !== null ? " superseded" : ""}`}>
                    <div>
                      <strong>{formatDay(m.performed_on)}</strong>{" "}
                      {m.sides.map((s) => (
                        <span key={s.side} className="side-value">
                          {SIDE_LABELS[s.side] && `${SIDE_LABELS[s.side]}: `}
                          {formatValue(s.value, spec.display_unit)}
                          {s.mean !== null && spec.scoring === "best-and-mean" && ` (media ${formatValue(s.mean, spec.display_unit)})`}
                          {" · "}{VALUE_KIND_LABELS[s.value_kind]} · {SOURCE_LABELS[s.measurement_source]}
                          {s.attempts.some((a) => a.stop_reason) && ` · ${s.attempts.filter((a) => a.stop_reason).map((a) => STOP_LABELS[a.stop_reason!]).join(", ")}`}
                        </span>
                      ))}
                      {m.side_difference !== null && <span className="side-value">{sideDifferenceText(m.side_difference, spec.display_unit)}</span>}
                      {m.superseded_by !== null && <span className="tag">Corregido</span>}
                      {m.supersedes !== null && <span className="tag">Corrección</span>}
                      {(m.metric_name !== spec.name || m.metric_version !== spec.version) && (
                        <span className="muted small"> · medido como «{m.metric_name}» (versión {m.metric_version})</span>
                      )}
                      <span className="muted small"> · {conditionsText(m)}</span>
                      {m.conditions.notes && <span className="muted small"> · {m.conditions.notes}</span>}
                    </div>
                    {m.superseded_by === null && (
                      <button type="button" className="btn btn-ghost small" aria-label={`Corregir resultado del ${formatDay(m.performed_on)}`} onClick={() => void startRecord(m.id, m.performed_on)}>
                        Corregir
                      </button>
                    )}
                  </li>
                ))}
              </ul>
            </>
          )}
        </section>
      )}
    </aside>
  );
}
