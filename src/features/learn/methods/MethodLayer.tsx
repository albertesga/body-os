// Sheet of a method: what it trains, how it is done and what supports it; and its exercise.
import { useCallback, useRef, useState } from "react";
import type { DomainRegistry } from "../../../ipc/bindings/learn/DomainRegistry";
import type { MethodView } from "../../../ipc/bindings/learn/MethodView";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { countOf, domainLook } from "../labels";
import { Big } from "../session/Frame";
import { ExerciseRun, usesText } from "./ExerciseRun";
import { SUPPORT, TASK, VERIFICATION } from "./labels";
import { LeaveAsk } from "./LeaveAsk";

export interface MethodTarget {
  domainId: string;
  methodKey: string;
  /** Straight to the exercise, when it was already chosen. */
  start?: boolean;
  repeats?: number | null;
}

export function MethodLayer(props: { target: MethodTarget; onClose: () => void; onOpenCard: (id: number) => void; onPlan: (domainId: string, methodKey: string) => void }) {
  const { domainId, methodKey, start, repeats } = props.target;
  const load = useLoad(useCallback(() => tools.getMethods(domainId), [domainId]));
  const [running, setRunning] = useState(!!start);
  const [leaving, setLeaving] = useState(false);
  const dirty = useRef(false);
  const onDirty = useCallback((d: boolean) => {
    dirty.current = d;
  }, []);
  const reg = load.data;
  const method = reg && [...reg.methods, ...reg.coreMethods].find((m) => m.key === methodKey);
  const assessment = method && reg.assessments.find((a) => a.key === method.assessmentKey);
  return (
    <Layer label={method?.label ?? "Método"} onClose={() => (dirty.current ? setLeaving(true) : props.onClose())}>
      {method && assessment ? (
        <div className="ses" data-plain data-domain={domainLook(domainId)}>
          <div className="ses-notes">{leaving && <LeaveAsk onStay={() => setLeaving(false)} onLeave={props.onClose} />}</div>
          {running ? (
            <ExerciseRun domainId={domainId} method={method} assessment={assessment} repeats={repeats} onDirty={onDirty} onOpenCard={props.onOpenCard} />
          ) : (
            <About registry={reg} method={method} onStart={() => setRunning(true)} onPlan={() => props.onPlan(domainId, methodKey)} />
          )}
        </div>
      ) : load.error || reg ? (
        <div className="layer-form">
          <Problem text={load.error ?? "Este método ya no existe."} />
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function About({ registry, method: m, onStart, onPlan }: { registry: DomainRegistry; method: MethodView; onStart: () => void; onPlan: () => void }) {
  const support = SUPPORT[m.evidenceStrength];
  const trains = registry.dimensions.find((d) => d.key === m.dimensionKey);
  const studies = m.references.map((r) => ({ link: r, study: registry.references.find((x) => x.id === r.referenceId) }));
  return (
    <div className="split">
      <div className="stage word-stage">
        <Big>{m.label}</Big>
        <p className="stage-note">{m.description}</p>
      </div>
      <div className="split-info">
        <h1 className="sr-only">{m.label}</h1>
        <p className="lead">{m.instructions}</p>
        <button type="button" className="btn-go" onClick={onStart}>
          Empezar
        </button>
        <dl className="card-details">
          {trains && (
            <div>
              <dt>Qué entrena</dt>
              <dd>
                {trains.label}: {trains.description}
              </dd>
            </div>
          )}
          <div>
            <dt>Qué se hace</dt>
            <dd>
              {TASK[m.interaction]}. {usesText(m)}
            </dd>
          </div>
          <div>
            <dt>{support.label}</dt>
            <dd>{m.evidenceStatement || support.about}</dd>
          </div>
          {m.populationLimitations && (
            <div>
              <dt>Con quién se ha probado</dt>
              <dd>{m.populationLimitations}</dd>
            </div>
          )}
        </dl>
        {studies.length > 0 && (
          <Fold summary={countOf(studies.length, "estudio", "estudios")}>
            <ul className="plain-list">
              {studies.map(({ link, study: s }) => (
                <li key={link.referenceId + link.supports}>
                  <div>
                    {s ? `${s.authors} (${s.year}). ${s.title}. ${s.venue}.` : link.referenceId}
                    {s?.doi && ` DOI ${s.doi}`}
                    <p className="muted">
                      Apoya: {link.supports}. {s && `${VERIFICATION[s.verification]}.`}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
          </Fold>
        )}
        <button type="button" className="btn-text" onClick={onPlan}>
          Repetir esto cada semana
        </button>
      </div>
    </div>
  );
}
