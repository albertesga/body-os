// What a session left. The time, what was looked at and what was recalled are told apart: time
// is not learning.
import type { FocusItemRef } from "../../../ipc/bindings/learn/FocusItemRef";
import type { FocusResults } from "../../../ipc/bindings/learn/FocusResults";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import { countOf, domainLook, longDate } from "../labels";
import { Big } from "../session/Frame";
import { minutesOf, PART_STATE, partName } from "./parts";

/** "Has recordado 3 de 5" and what was written, only with what there is. */
export function shownText(r: FocusResults): string[] {
  return [
    r.reviewsCompleted > 0 && `${r.reviewsSuccess} de ${countOf(r.reviewsCompleted, "respuesta acertada", "respuestas acertadas")}`,
    r.tasksCompleted > 0 && countOf(r.tasksCompleted, "ejercicio escrito o hablado", "ejercicios escritos o hablados"),
  ].filter((t): t is string => !!t);
}

export function FocusSummary({ session: s, onOpenCard, onDone }: { session: FocusSessionDetail; onOpenCard: (id: number) => void; onDone?: () => void }) {
  const minutes = minutesOf(s.activeSeconds);
  const shown = shownText(s.results);
  return (
    <div className="split" data-domain={domainLook(s.domainId)}>
      <div className="stage word-stage">
        <Big>{minutes > 0 ? countOf(minutes, "minuto", "minutos") : "Menos de un minuto"}</Big>
        <p className="stage-note">
          {[s.itemTitle ?? s.topicName ?? s.domainName, longDate(s.startedAt)].join(", ")}. Las pausas no cuentan.
        </p>
      </div>
      <div className="split-info">
        <h1 className="ask">{onDone ? "Sesión guardada" : "Lo que hiciste"}</h1>
        {s.objective && <p className="lead">{s.objective}</p>}
        <section aria-label="Lo que has demostrado">
          <h2>Sin mirar</h2>
          <p>{shown.length > 0 ? `${shown.join(" y ")}.` : "En esta sesión no hubo preguntas ni ejercicios."}</p>
          {s.results.delayedReviewsSuccess > 0 && <p className="muted">{countOf(s.results.delayedReviewsSuccess, "acierto fue", "aciertos fueron")} de algo visto otro día, que es lo que más dice.</p>}
        </section>
        <section aria-label="Partes">
          <h2>Partes</h2>
          <ul className="rows">
            {s.stages.map((x) => (
              <li key={x.position} className="row-line">
                <span>
                  <b>{partName(x)}</b> {x.methodLabel}
                </span>
                <em>
                  {PART_STATE[x.state]}
                  {minutesOf(x.activeSeconds) > 0 && `, ${minutesOf(x.activeSeconds)} min`}
                </em>
              </li>
            ))}
          </ul>
        </section>
        <Cards title="Tarjetas nuevas" items={s.newConcepts} onOpenCard={onOpenCard} />
        <Cards title="Tarjetas que ya conocías" items={s.concepts.filter((c) => !s.newConcepts.some((n) => n.id === c.id))} onOpenCard={onOpenCard} />
        {(s.difficulties || s.reflection || s.notes || s.confidence !== null) && (
          <dl className="card-details">
            {[
              ["Lo que te costó", s.difficulties],
              ["Algo más", s.reflection],
              ["Notas", s.notes],
              ["Seguridad", s.confidence === null ? "" : `${s.confidence} de 5`],
            ].map(
              ([label, text]) =>
                text && (
                  <div key={label}>
                    <dt>{label}</dt>
                    <dd>{text}</dd>
                  </div>
                ),
            )}
          </dl>
        )}
        {onDone && (
          <button type="button" className="btn-go" autoFocus onClick={onDone}>
            Listo
          </button>
        )}
      </div>
    </div>
  );
}

function Cards({ title, items, onOpenCard }: { title: string; items: FocusItemRef[]; onOpenCard: (id: number) => void }) {
  if (items.length === 0) return null;
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <ul className="word-list">
        {items.map((c) => (
          <li key={c.id}>
            <button type="button" className="btn-text" onClick={() => onOpenCard(c.id)}>
              {c.title}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
