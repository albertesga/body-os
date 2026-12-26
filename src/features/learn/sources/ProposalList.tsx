// Cards that could come from a source, one by one. None exists until the user looks at it and
// saves it; the discarded ones can come back.
import { useState } from "react";
import type { Candidate } from "../../../ipc/bindings/learn/Candidate";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { CardForm } from "../CardForm";

export function ProposalList(props: { proposals: Candidate[]; state: LearnState; onChanged: () => void }) {
  const [making, setMaking] = useState<Candidate>();
  const { busy, error, act } = useAct();
  const waiting = props.proposals.filter((p) => p.status === "pending");
  const discarded = props.proposals.filter((p) => p.status === "rejected");
  const decide = (p: Candidate, rejected: boolean) => void act(() => tools.setProposalRejected(p.id, rejected), props.onChanged);
  return (
    <>
      {waiting.length > 0 && (
        <ul className="rows" aria-label="Propuestas">
          {waiting.map((p) => (
            <li key={p.id} className="row-line">
              <span>
                <b>{p.title}</b> {p.originLabel}
              </span>
              <span className="row">
                <button type="button" className="btn btn-primary" disabled={busy} aria-label={`Revisar «${p.title}»`} onClick={() => setMaking(p)}>
                  Revisar
                </button>
                <button type="button" className="btn" disabled={busy} aria-label={`Descartar «${p.title}»`} onClick={() => decide(p, true)}>
                  Descartar
                </button>
              </span>
            </li>
          ))}
        </ul>
      )}
      <Problem text={error} />
      {discarded.length > 0 && (
        <Fold summary={`Descartadas (${discarded.length})`}>
          <ul className="rows">
            {discarded.map((p) => (
              <li key={p.id} className="row-line">
                <span>{p.title}</span>
                <button type="button" className="btn" disabled={busy} aria-label={`Recuperar «${p.title}»`} onClick={() => decide(p, false)}>
                  Recuperar
                </button>
              </li>
            ))}
          </ul>
        </Fold>
      )}
      {making && (
        <CardForm
          state={props.state}
          start={{ from: "proposal", id: making.id, domainId: making.suggestedDomainId }}
          onClose={() => setMaking(undefined)}
          onSaved={() => {
            setMaking(undefined);
            props.onChanged();
          }}
        />
      )}
    </>
  );
}
