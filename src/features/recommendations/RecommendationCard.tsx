import { useState } from "react";
import type { Decision } from "../../ipc/bindings/Decision";
import type { Destination } from "../../ipc/bindings/Destination";
import type { DismissReason } from "../../ipc/bindings/DismissReason";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import type { Visual } from "../../shared/pictures";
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
  WARNINGS,
  adviceTitle,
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

export function RecommendationCard(props: { rec: RuleRecommendation; look: Visual; wu: WeightUnit; busy: boolean; onDecide: Decide; onNavigate: Navigate }) {
  const { rec } = props;
  const [dismissing, setDismissing] = useState(false);
  const [reason, setReason] = useState<DismissReason | "">("");
  const [fatigue, setFatigue] = useState<number | null>(null);
  const title = RULE_LABELS[rec.rule.id];
  const decide = (d: Decision) => props.onDecide(rec, d, d === "dismissed" && reason ? reason : null, rec.question ? fatigue : null);
  const c = rec.confidence;

  const warning = WARNINGS[rec.rule.id];
  return (
    <article className="rec-card" aria-label={`${title}: ${subjectName(rec)}`} data-zone={props.look.zone}>
      <div className="rec-look">{props.look.exercise && <ExerciseArt exercise={props.look.exercise} decorative />}</div>
      <div className="rec-body">
        <h2>{adviceTitle(rec)}</h2>
        <p>{detectedText(rec, props.wu)}</p>
        {warning && <p>{warning}</p>}

        <section aria-label="Qué podrías hacer">
          <h3>Qué podrías hacer</h3>
          <OptionList rec={rec} onNavigate={props.onNavigate} />
        </section>

        <p className="rec-fixed">
          <strong>{NOT_DIAGNOSIS}</strong> {NOTHING_CHANGED}
        </p>

        <Fold summary="Por qué te lo decimos">
          <section aria-label="Datos">
            <h4>Datos</h4>
            <EvidenceView rec={rec} wu={props.wu} />
          </section>
          <section aria-label="Regla">
            <h4>Regla: {title}</h4>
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
        </Fold>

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
              <button type="button" className="btn btn-primary" disabled={props.busy} onClick={() => decide("dismissed")}>
                Quitar consejo
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => setDismissing(false)}>
                Cancelar
              </button>
            </>
          ) : (
            <>
              <button type="button" className="btn btn-primary" disabled={props.busy} onClick={() => decide("accepted")}>
                Lo tendré en cuenta
              </button>
              <button type="button" className="btn" disabled={props.busy} onClick={() => decide("ignored")}>
                Ahora no
              </button>
              <button type="button" className="btn btn-ghost" disabled={props.busy} onClick={() => setDismissing(true)}>
                No me sirve
              </button>
            </>
          )}
        </div>
      </div>
    </article>
  );
}
