import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { MetricHistory } from "../../ipc/bindings/MetricHistory";
import type { ReadinessCheck } from "../../ipc/bindings/ReadinessCheck";
import type { RecordOutcome } from "../../ipc/bindings/RecordOutcome";
import { formatNumber } from "../../shared/units";
import { ComparisonTable } from "./ComparisonTable";
import {
  EVIDENCE_HINTS, EVIDENCE_LABELS, INTENSITY_LABELS, POPULATION_NOTE, READINESS_OUTCOME_LABELS, SIDE_LABELS, SOURCE_LABELS,
  STAT_LABELS, STOP_LABELS, UNIT_LABELS, VALUE_KIND_LABELS, categoryLabel, formatDay, formatValue,
} from "./labels";
import { MetricChart } from "./MetricChart";
import type { MetricView } from "./model";
import { isVerified } from "./model";
import { ReadinessForm } from "./ReadinessForm";
import { ResultForm } from "./ResultForm";

type Mode = { kind: "card" } | { kind: "readiness" } | { kind: "form"; supersedes: number | null } | { kind: "saved"; outcome: RecordOutcome };

const FREQ = { monthly: "mensual", quarterly: "trimestral" } as const;

function ReliabilityList(props: { view: MetricView; lib: AssessmentLibrary }) {
  const { view, lib } = props;
  if (view.reliability.length === 0)
    return <p className="muted small">Error típico, CV, ICC y MDC: sin dato verificado.</p>;
  return (
    <ul className="reliability">
      {view.reliability.map((r, i) => {
        const ok = isVerified(lib, r.source_id);
        const unit = r.statistic === "icc" ? "" : r.statistic === "cv-percent" ? " %" : ` ${UNIT_LABELS[view.spec.display_unit]}`;
        const conv = (v: number) => (r.statistic === "icc" || r.statistic === "cv-percent" ? v : view.spec.display_unit === "cm" ? v * 100 : v);
        const val = r.value !== null ? formatNumber(conv(r.value)) : `${formatNumber(conv(r.low ?? 0))}–${formatNumber(conv(r.high ?? 0))}`;
        return (
          <li key={i}>
            <strong>{STAT_LABELS[r.statistic]}</strong> {ok ? `${val}${unit}` : "pendiente de verificar"}
            <span className="muted small"> · {r.population} · {r.protocol_note} · {r.source_id}</span>
          </li>
        );
      })}
      <li className="muted small">{POPULATION_NOTE}</li>
    </ul>
  );
}

export function MetricPanel(props: { lib: AssessmentLibrary; view: MetricView; today: string; onClose: () => void; onEdit?: () => void }) {
  const { lib, view, today } = props;
  const spec = view.spec;
  const [mode, setMode] = useState<Mode>({ kind: "card" });
  const [history, setHistory] = useState<MetricHistory>();
  const [readiness, setReadiness] = useState<ReadinessCheck | null>(null);
  const [error, setError] = useState<string>();
  const reload = () => api.getMetricHistory(spec.id).then(setHistory, (e) => setError(errorMessage(e)));
  useEffect(() => {
    void reload();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [spec.id]);

  const startRecord = async () => {
    setError(undefined);
    if (spec.intensity !== "max") return setMode({ kind: "form", supersedes: null });
    try {
      const c = await api.getReadinessCheck(today);
      setReadiness(c);
      setMode(c ? { kind: "form", supersedes: null } : { kind: "readiness" });
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const blocked = spec.intensity === "max" && readiness?.outcome === "not-cleared";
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
      {readiness && spec.intensity === "max" && (
        <p className={`banner ${blocked ? "banner-error" : readiness.outcome === "caution" ? "banner-warn" : "banner-ok"}`} role="status">
          {READINESS_OUTCOME_LABELS[readiness.outcome]} {blocked && lib.referral_text}
        </p>
      )}
      {mode.kind === "form" && !blocked && (
        <ResultForm
          spec={spec}
          today={today}
          supersedes={mode.supersedes}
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
          <ComparisonTable
            comparison={mode.outcome.comparison}
            unit={spec.display_unit}
            threshold={history?.threshold ?? null}
            estimated={mode.outcome.measurement.sides.some((s) => s.value_kind === "estimated")}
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
              <dt>Calentamiento</dt><dd>{t.warmup}</dd>
              <dt>Intentos</dt><dd>{spec.attempts ? `${spec.attempts.min}–${spec.attempts.max}` : "1 valor"}</dd>
              <dt>Descansos</dt><dd>{t.rest}</dd>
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
                  estimated={history.latest.length > 0 && history.measurements.some((m) => m.sides.some((s) => s.value_kind === "estimated"))}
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
                      {m.superseded_by !== null && <span className="tag">Corregido</span>}
                      {m.supersedes !== null && <span className="tag">Corrección</span>}
                      {m.conditions.notes && <span className="muted small"> · {m.conditions.notes}</span>}
                    </div>
                    {m.superseded_by === null && (
                      <button type="button" className="btn btn-ghost small" aria-label={`Corregir resultado del ${formatDay(m.performed_on)}`} onClick={() => setMode({ kind: "form", supersedes: m.id })}>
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
