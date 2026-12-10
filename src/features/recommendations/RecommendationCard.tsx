import { useState } from "react";
import type { Decision } from "../../ipc/bindings/Decision";
import type { Destination } from "../../ipc/bindings/Destination";
import type { DismissReason } from "../../ipc/bindings/DismissReason";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { EvidenceView } from "./EvidenceView";
import {
  ACTION_LABELS,
  CONFIDENCE_LABELS,
  CONFIDENCE_NOTE,
  DESTINATION_LABELS,
  DISMISS_LABELS,
  FATIGUE_LEVELS,
  FATIGUE_QUESTION,
  NOTHING_CHANGED,
  NOT_DIAGNOSIS,
  ORIGIN_LABELS,
  PARAM_LABELS,
  REASON_LABELS,
  RULE_LABELS,
  detectedText,
  paramValue,
  subjectName,
} from "./labels";

export type Navigate = (to: Destination, targetId: string | null) => void;
export type Decide = (rec: RuleRecommendation, decision: Decision, reason: DismissReason | null, fatigue: number | null) => void;

/** Links to the screens where the user can act by hand. Nothing changes on its own. */
export function OptionList(props: { rec: RuleRecommendation; onNavigate: Navigate }) {
  return (
    <ul className="rec-options">
      {props.rec.options.map((o, i) => (
        <li key={`${o.code}-${i}`}>
          <span>{ACTION_LABELS[o.code]}</span>
          {o.destination && (
            <button type="button" className="btn btn-ghost small" onClick={() => props.onNavigate(o.destination!, o.target_id)}>
              {DESTINATION_LABELS[o.destination]}
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}

export function RecommendationCard(props: { rec: RuleRecommendation; wu: WeightUnit; busy: boolean; onDecide: Decide; onNavigate: Navigate }) {
  const { rec } = props;
  const [dismissing, setDismissing] = useState(false);
  const [reason, setReason] = useState<DismissReason | "">("");
  const [fatigue, setFatigue] = useState<number | null>(null);
  const title = RULE_LABELS[rec.rule.id];
  const decide = (d: Decision) => props.onDecide(rec, d, d === "dismissed" && reason ? reason : null, rec.question ? fatigue : null);
  const c = rec.confidence;

  return (
    <article className="rec-card" aria-label={`${title}: ${subjectName(rec)}`} data-confidence={c.level}>
      <header className="rec-card-head">
        <h3>{title}</h3>
        <span className="tag" data-level={c.level}>
          {CONFIDENCE_LABELS[c.level]}
        </span>
      </header>

      <section aria-label="Qué se ha detectado">
        <h4>Qué se ha detectado</h4>
        <p>{detectedText(rec, props.wu)}</p>
      </section>

      <section aria-label="Datos">
        <h4>Datos</h4>
        <EvidenceView rec={rec} wu={props.wu} />
      </section>

      <section aria-label="Regla">
        <h4>Regla</h4>
        <p className="small">
          <code>{rec.rule.id}</code> v{rec.rule.version}
        </p>
        <ul className="small rec-params">
          {rec.rule.params.map((p) => (
            <li key={p.id}>
              {PARAM_LABELS[p.id] ?? p.id}: {paramValue(p.value, p.unit)} <span className="muted">({ORIGIN_LABELS[p.origin]})</span>
            </li>
          ))}
        </ul>
      </section>

      <section aria-label="Qué podrías hacer">
        <h4>Qué podrías hacer</h4>
        <OptionList rec={rec} onNavigate={props.onNavigate} />
      </section>

      <section aria-label="Confianza">
        <h4>Confianza</h4>
        <p className="small">
          {CONFIDENCE_LABELS[c.level]} · {c.data_used} datos usados (mínimo de la regla: {c.minimum})
        </p>
        {c.reasons.length > 0 ? (
          <ul className="small">
            {c.reasons.map((r) => (
              <li key={r}>{REASON_LABELS[r]}</li>
            ))}
          </ul>
        ) : (
          <p className="small muted">Sin motivos de rebaja.</p>
        )}
        <p className="muted small">{CONFIDENCE_NOTE}</p>
      </section>

      <p className="rec-fixed small">
        <strong>{NOT_DIAGNOSIS}</strong> {NOTHING_CHANGED}
      </p>

      {rec.question === "fatigue" && (
        <fieldset className="rec-fatigue">
          <legend className="small">{FATIGUE_QUESTION}</legend>
          <div className="segmented" role="radiogroup" aria-label="Fatiga">
            {[1, 2, 3, 4, 5].map((n) => (
              <button
                key={n}
                type="button"
                role="radio"
                aria-checked={fatigue === n}
                className="btn btn-ghost small"
                onClick={() => setFatigue(fatigue === n ? null : n)}
              >
                {n} · {FATIGUE_LEVELS[n]}
              </button>
            ))}
          </div>
          <p className="muted small">Se guarda solo en este equipo, con tu decisión.</p>
        </fieldset>
      )}

      <div className="rec-actions">
        {dismissing ? (
          <>
            <label className="field small">
              <span>Motivo (opcional)</span>
              <select value={reason} onChange={(ev) => setReason(ev.target.value as DismissReason | "")}>
                <option value="">Sin motivo</option>
                {(Object.keys(DISMISS_LABELS) as DismissReason[]).map((r) => (
                  <option key={r} value={r}>
                    {DISMISS_LABELS[r]}
                  </option>
                ))}
              </select>
            </label>
            <button type="button" className="btn btn-primary small" disabled={props.busy} onClick={() => decide("dismissed")}>
              Confirmar descarte
            </button>
            <button type="button" className="btn btn-ghost small" onClick={() => setDismissing(false)}>
              Cancelar
            </button>
          </>
        ) : (
          <>
            <button type="button" className="btn btn-primary small" disabled={props.busy} onClick={() => decide("accepted")}>
              Aceptar
            </button>
            <button type="button" className="btn small" disabled={props.busy} onClick={() => decide("ignored")}>
              Ignorar
            </button>
            <button type="button" className="btn btn-ghost small" disabled={props.busy} onClick={() => setDismissing(true)}>
              Descartar
            </button>
          </>
        )}
      </div>
    </article>
  );
}
