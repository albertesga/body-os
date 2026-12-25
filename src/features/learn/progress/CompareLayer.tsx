// One domain in a period, next to the period before.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { Period } from "../../../ipc/bindings/learn/Period";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem } from "../../../shared/bits";
import { DomainTabs } from "../DomainTabs";
import { domainLook } from "../labels";
import { DomainFigures } from "./figures";

const PERIODS: { id: Period; label: string }[] = [
  { id: "d7", label: "7 días" },
  { id: "d30", label: "30 días" },
  { id: "d90", label: "3 meses" },
  { id: "m6", label: "6 meses" },
  { id: "y1", label: "Un año" },
  { id: "all", label: "Todo" },
];

export function CompareLayer(props: { state: LearnState; domainId: string; onClose: () => void }) {
  const [domain, setDomain] = useState(props.domainId);
  const [period, setPeriod] = useState<Period>("d30");
  const load = useLoad(useCallback(() => tools.comparePeriods(domain, period), [domain, period]));
  return (
    <Layer label="Comparar con antes" onClose={props.onClose}>
      <div className="wide-sheet" data-domain={domainLook(domain)}>
        <h1>Comparar con antes</h1>
        <DomainTabs state={props.state} value={domain} onChange={setDomain} />
        <Picks label="Cuánto tiempo" value={period} onChange={setPeriod} options={PERIODS} />
        <Problem text={load.error} />
        {!load.data && !load.error && <p className="loading">Cargando…</p>}
        {load.data && (
          <>
            {period !== "all" && <p className="muted">«Antes» son los mismos días justo anteriores.</p>}
            <DomainFigures data={load.data} />
            <Fold summary="Qué dicen estos datos y qué no">
              <ul>
                {load.data.limitations.map((l) => (
                  <li key={l}>{l}</li>
                ))}
                {load.data.rubrics.length > 0 && <li>{load.data.rubricNote}</li>}
              </ul>
            </Fold>
          </>
        )}
      </div>
    </Layer>
  );
}
