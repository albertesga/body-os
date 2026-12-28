// The study that comes next: a planned session or the one Aprender proposes, with what it
// brings, how long it lasts and one button to start it.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { StudyStatus } from "../../ipc/bindings/StudyStatus";
import type { DomainToday } from "../../ipc/bindings/learn/DomainToday";
import type { Today } from "../../ipc/bindings/learn/Today";
import { hourText } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { domainLook, isWorkshop, sizeText, topicWord } from "../learn/labels";
import type { StudyTarget } from "../learn/session/SessionLayer";
import { LONGEST, Sizes } from "../learn/Sizes";

/** Domain of a block, or the one Aprender proposes. */
export const studyDomain = (plan: Today, block?: StudyBlock) =>
  block ? plan.domains.find((d) => d.domainId === block.domain_id) : (plan.domains.find((d) => d.domainId === plan.suggestedDomainId) ?? plan.domains[0]);

/** What comes next in it: a session of its workshop or a topic. */
export const nextTitle = (d: DomainToday | undefined) => d?.workshop?.title ?? d?.moduleTitle;

export function StudyHero(props: {
  plan: Today;
  /** Without it, the session that Aprender proposes. */
  block?: StudyBlock;
  /** "Jueves 10". */
  day: string;
  onStudy: (t: StudyTarget) => void;
  /** The day has to be read again. */
  onChanged: () => void;
}) {
  const { plan, block } = props;
  /** The user may prefer another domain to the proposed one. */
  const [other, setOther] = useState<string>();
  const d = plan.domains.find((x) => !block && x.domainId === other) ?? studyDomain(plan, block);
  // A guided session lasts an hour at most, although the block is longer.
  const [minutes, setMinutes] = useState(Math.min(LONGEST, block?.duration_min ?? plan.defaultMinutes));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const pending = !block || block.status === "pending";
  const domainId = d?.domainId ?? block?.domain_id ?? null;
  const name = block?.title ?? d?.name ?? "";

  const setStatus = async (id: number, status: StudyStatus) => {
    setBusy(true);
    setError(undefined);
    try {
      await api.setStudyStatus(id, status);
      props.onChanged();
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  /** A planned workshop, also when every session is done: it opens the last one. */
  const workshop = isWorkshop(domainId) && (!!block || !!d?.workshop);
  const usual = d?.sizes.find((s) => s.minutes === plan.defaultMinutes);
  const reviews = workshop && !!usual && usual.reviews + usual.newCards > 0;
  const title = !pending ? `${block.status === "done" ? "Hecha" : "Saltada"}: ${name}` : block?.start_min != null ? `A las ${hourText(block.start_min)}, ${name}` : block ? `Hoy, ${name}` : `Te toca ${name}`;
  const brings = sizeText(d?.sizes.find((s) => s.minutes === minutes));
  return (
    <section className="hero" data-domain={domainLook(domainId)} aria-label="Estudio de hoy">
      <div className="hero-text">
        <p>{props.day}</p>
        <div>
          <h1 tabIndex={-1}>{title}</h1>
          {pending && <p className="lead">{workshop ? [nextTitle(d), "1 hora de vídeo y práctica"].filter(Boolean).join(", ") : [nextTitle(d), brings || `${minutes} minutos`].filter(Boolean).join(", ")}</p>}
        </div>
        <div className="stack">
          {!block && plan.domains.length > 1 && (
            <div className="sizes" role="group" aria-label="Qué estudiar">
              {plan.domains.map((x) => (
                <button key={x.domainId} type="button" aria-pressed={x === d} onClick={() => setOther(x.domainId)}>
                  {x.name}
                </button>
              ))}
            </div>
          )}
          {pending && domainId && !workshop && <Sizes value={minutes} onChange={setMinutes} />}
          <div className="row">
            {pending && domainId && (
              <button
                type="button"
                className="btn btn-on btn-xl"
                onClick={() => props.onStudy(workshop ? { kind: "workshop", domainId, blockId: block?.id } : { kind: "session", domainId, minutes, blockId: block?.id })}
              >
                {workshop ? "Ir a la sesión" : "Estudiar"}
              </button>
            )}
            {pending && domainId && reviews && (
              <button type="button" className="btn btn-outline" onClick={() => props.onStudy({ kind: "session", domainId, minutes: plan.defaultMinutes })}>
                Repasar {plan.defaultMinutes} min
              </button>
            )}
            {block && pending && (
              <>
                <button type="button" className="btn btn-outline" disabled={busy} onClick={(e) => isFirstClick(e) && void setStatus(block.id, "done")}>
                  Ya está hecha
                </button>
                <button type="button" className="btn-text" disabled={busy} onClick={(e) => isFirstClick(e) && void setStatus(block.id, "skipped")}>
                  Hoy no
                </button>
              </>
            )}
            {block && !pending && (
              <button type="button" className="btn btn-outline" disabled={busy} onClick={(e) => isFirstClick(e) && void setStatus(block.id, "pending")}>
                Volver a dejarla pendiente
              </button>
            )}
          </div>
          {error && (
            <p className="banner banner-error" role="alert">
              {error}
            </p>
          )}
        </div>
      </div>
      <div className="hero-art hero-word">
        <p className="big" aria-hidden="true">
          {topicWord(nextTitle(d) ?? name)}
        </p>
      </div>
    </section>
  );
}
