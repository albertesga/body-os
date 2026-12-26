// Every way of practising a theme, with what supports each one.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { MethodView } from "../../../ipc/bindings/learn/MethodView";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem } from "../../../shared/bits";
import { chosenDomains, DomainTabs } from "../DomainTabs";
import { domainLook } from "../labels";
import { SUPPORT } from "./labels";

export function MethodsLayer(props: { state: LearnState; domainId?: string; onClose: () => void; onOpenMethod: (domainId: string, methodKey: string) => void }) {
  const [domain, setDomain] = useState(props.domainId ?? chosenDomains(props.state)[0]?.id ?? "");
  const load = useLoad(useCallback(() => tools.getMethods(domain), [domain]));
  const reg = load.data;
  const open = (m: MethodView) => props.onOpenMethod(domain, m.key);
  return (
    <Layer label="Todos los métodos" onClose={props.onClose}>
      <div className="wide-sheet" data-domain={domainLook(domain)}>
        <h1>Todos los métodos</h1>
        <DomainTabs state={props.state} value={domain} onChange={setDomain} />
        <Problem text={load.error} />
        {reg && reg.domainId === domain && (
          <>
            {!reg.isGeneric && <Methods title="Propios de este tema" list={reg.methods} onOpen={open} />}
            <Methods title={reg.isGeneric ? "Para practicar" : "Sirven para todo"} list={reg.coreMethods.length > 0 ? reg.coreMethods : reg.methods} onOpen={open} />
          </>
        )}
      </div>
    </Layer>
  );
}

function Methods({ title, list, onOpen }: { title: string; list: MethodView[]; onOpen: (m: MethodView) => void }) {
  return (
    <section>
      <h2>{title}</h2>
      <ul className="rows">
        {list.map((m) => (
          <li key={m.key}>
            <button type="button" onClick={() => onOpen(m)}>
              <b>{m.label}</b>
              <span>{m.description}</span>
              <em>{SUPPORT[m.evidenceStrength].label}</em>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
