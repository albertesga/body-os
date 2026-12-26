// What the user has written and said while practising, newest first.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { PortfolioEntry } from "../../../ipc/bindings/learn/PortfolioEntry";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { chosenDomains, DomainTabs } from "../DomainTabs";
import { domainLook, longDate } from "../labels";

const dateOf = (e: PortfolioEntry) => (e.kind === "card" ? e.createdAt : e.occurredAt);

export function WorksLayer(props: { state: LearnState; onClose: () => void; onOpenCard: (id: number) => void }) {
  const [domain, setDomain] = useState(chosenDomains(props.state)[0]?.id ?? "");
  const load = useLoad(useCallback(() => tools.getPortfolio(domain), [domain]));
  const all = [...(load.data ?? [])].sort((a, b) => dateOf(b).localeCompare(dateOf(a)));
  return (
    <Layer label="Lo que has hecho" onClose={props.onClose}>
      <div className="wide-sheet" data-domain={domainLook(domain)}>
        <h1>Lo que has hecho</h1>
        <DomainTabs state={props.state} value={domain} onChange={setDomain} />
        <Problem text={load.error} />
        {load.data && all.length === 0 && <p className="muted">Aquí se guardan los textos y los discursos de los métodos en los que escribes o hablas.</p>}
        <ol className="works">
          {all.map((e) => (
            <li key={`${e.kind}-${e.kind === "card" ? e.itemId : e.attemptId}`}>
              <p className="muted">{longDate(dateOf(e))}</p>
              <h2>{e.kind === "card" ? e.title : e.methodLabel}</h2>
              <p className="muted">{e.kind === "card" ? e.typeLabel : e.prompt}</p>
              {(e.kind === "card" ? [e.text] : e.texts).filter(Boolean).map((t, i) => (
                <p key={i} className="pre">
                  {t}
                </p>
              ))}
              {e.kind === "card" && (
                <button type="button" className="btn-text" onClick={() => props.onOpenCard(e.itemId)}>
                  Ver la tarjeta
                </button>
              )}
            </li>
          ))}
        </ol>
      </div>
    </Layer>
  );
}
