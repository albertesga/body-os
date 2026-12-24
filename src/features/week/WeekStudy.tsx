// The study of the week in the side column, and the proposal to share it out.
import { useEffect, useRef } from "react";
import type { ProposedStudy } from "../../ipc/bindings/ProposedStudy";
import type { StudyProposal } from "../../ipc/bindings/StudyProposal";
import type { WeekStudy } from "../../ipc/bindings/WeekStudy";
import { dayLabel, durationText, hourText } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";

/** Nothing while Aprender is not set up. */
export function StudySummary(props: { study: WeekStudy; canShare: boolean; onShare: () => void }) {
  const { status, blocks } = props.study;
  if (status === "off") return null;
  const planned = blocks.filter((b) => b.status === "pending" || b.status === "done");
  const done = planned.filter((b) => b.status === "done").length;
  return (
    <section aria-labelledby="wk-study">
      <h2 id="wk-study">Estudio</h2>
      {status === "failed" ? (
        <p className="banner banner-warn" role="alert">
          No se ha podido leer tu estudio. El resto de la semana está bien.
        </p>
      ) : (
        <>
          <p className="muted">
            {planned.length === 0
              ? "Esta semana no tiene sesiones de estudio."
              : `${planned.length} ${planned.length === 1 ? "sesión" : "sesiones"}${done > 0 ? `, ${done} ${done === 1 ? "hecha" : "hechas"}` : ""}.`}
          </p>
          {props.canShare && (
            <div className="wk-fill">
              <button type="button" className="btn btn-ghost" onClick={(e) => isFirstClick(e) && props.onShare()}>
                Repartir el estudio
              </button>
            </div>
          )}
        </>
      )}
    </section>
  );
}

/** The proposed sessions, before anything is saved. Each one can be left out. */
export function StudyProposalPanel(props: { proposal: StudyProposal; onDrop: (s: ProposedStudy) => void; onAccept: () => void; onCancel: () => void }) {
  const { placed, full_days } = props.proposal;
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => title.current?.focus({ preventScroll: true }), []);
  return (
    <section className="wk-panel" aria-labelledby="wk-study-proposal">
      <h2 id="wk-study-proposal" ref={title} tabIndex={-1}>
        {placed.length > 0 ? "Estudio propuesto" : "Nada que repartir"}
      </h2>
      {placed.length > 0 && (
        <ul className="plain-list">
          {placed.map((p) => {
            const when = `${dayLabel(p.date)} a las ${hourText(p.start_min)}`;
            return (
              <li key={`${p.id}-${p.domain_id}-${p.date}-${p.start_min}`}>
                <span>
                  {p.title}
                  <small>
                    {when}, {durationText(p.duration_min)}
                  </small>
                </span>
                <button type="button" className="btn small" aria-label={`Quitar ${p.title}, ${when}`} onClick={() => props.onDrop(p)}>
                  Quitar
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {full_days.length > 0 && <p>Sin hueco: {full_days.map(dayLabel).join(", ")}.</p>}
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
