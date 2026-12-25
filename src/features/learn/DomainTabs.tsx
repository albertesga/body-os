import type { LearnState } from "../../ipc/bindings/LearnState";
import { domainLook } from "./labels";

/** The themes the user studies, each with its name. */
export const chosenDomains = (state: LearnState) => (state.settings?.domains ?? []).map((id) => state.domains.find((d) => d.id === id)).filter((d) => !!d);

export function DomainTabs(props: { state: LearnState; value: string; onChange: (id: string) => void }) {
  const domains = chosenDomains(props.state);
  if (domains.length < 2) return null;
  return (
    <div className="domain-tabs" role="group" aria-label="De qué">
      {domains.map((d) => (
        <button key={d.id} type="button" data-domain={domainLook(d.id)} aria-pressed={d.id === props.value} onClick={() => props.onChange(d.id)}>
          {d.name}
        </button>
      ))}
    </div>
  );
}
