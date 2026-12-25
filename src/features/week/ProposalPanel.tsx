// The proposed hours, before anything is saved.
import { useEffect, useRef } from "react";
import type { WeekProposal } from "../../ipc/bindings/WeekProposal";
import { dayLabel, hourText } from "../../shared/dates";
import { sessionName } from "../../shared/labels";

export function ProposalPanel(props: { proposal: WeekProposal; onAccept: () => void; onCancel: () => void }) {
  const { placed, no_room } = props.proposal;
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus({ preventScroll: true }), []);
  return (
    <section className="wk-panel" aria-labelledby="wk-proposal">
      <h2 id="wk-proposal" ref={title} tabIndex={-1}>
        {placed.length > 0 ? "Horas propuestas" : "No queda hueco"}
      </h2>
      {placed.length > 0 && (
        <ul className="plain-list">
          {placed.map((p) => (
            <li key={p.calendar_entry_id}>
              <span>
                {sessionName(p.title)}
                <small>
                  {dayLabel(p.date)} a las {hourText(p.start_min)}
                  {p.changes_day && ", cambia de día"}
                </small>
              </span>
            </li>
          ))}
        </ul>
      )}
      {no_room.length > 0 && <p>Sin hueco esta semana: {no_room.map((s) => sessionName(s.title)).join(", ")}.</p>}
      <div className="wk-actions">
        {placed.length > 0 && (
          <button type="button" className="btn btn-primary" onClick={props.onAccept}>
            Aceptar
          </button>
        )}
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </section>
  );
}
