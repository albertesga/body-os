import { useState } from "react";
import type { DimensionView } from "../../ipc/bindings/DimensionView";
import { Fold } from "../../shared/Fold";
import { MetricCardView } from "./MetricCardView";

/** One dimension: measured cards first, then "Falta por medir" folded. Collapsible; without
 * any data it starts folded, and it opens when one of its cards is asked for. */
export function DimensionPanel(props: {
  dimension: DimensionView;
  expandedKey: string | null;
  onExpand: (key: string | null) => void;
  today: string;
  onChanged: () => void;
  onCreateMetric: () => void;
}) {
  const d = props.dimension;
  const [chosen, setChosen] = useState<boolean>();
  const cards = d.subdimensions.flatMap((s) => s.cards.map((c) => ({ c, sub: s.name })));
  const measured = cards.filter((x) => x.c.current !== null);
  const missing = cards.filter((x) => x.c.current === null);
  const noMetric = d.subdimensions.filter((s) => !s.in_catalog && s.cards.length === 0);
  const asked = cards.find((x) => x.c.key === props.expandedKey);
  const open = asked !== undefined || (chosen ?? measured.length > 0);
  const toggle = () => {
    setChosen(!open);
    if (open && asked) props.onExpand(null);
  };
  const headId = `dim-${d.id}`;
  const card = (x: (typeof cards)[number]) => (
    <MetricCardView
      key={x.c.key}
      card={x.c}
      expanded={props.expandedKey === x.c.key}
      onToggle={() => props.onExpand(props.expandedKey === x.c.key ? null : x.c.key)}
      today={props.today}
      onChanged={props.onChanged}
    />
  );
  return (
    <section className="dimension" aria-labelledby={headId} data-open={open || undefined}>
      <header className="dimension-head">
        <h3 id={headId}>{d.name}</h3>
        {measured.length === 0 && <span className="muted">Sin datos: falta por medir</span>}
        <button type="button" className="btn btn-ghost small" aria-expanded={open} aria-controls={`${headId}-body`} onClick={toggle}>
          {open ? "Plegar" : "Desplegar"}
        </button>
      </header>
      {open && (
        <div id={`${headId}-body`}>
          {measured.length === 0 ? (
            <p className="muted">Aún no hay datos en este periodo.</p>
          ) : (
            d.subdimensions
              .filter((s) => s.cards.some((c) => c.current !== null))
              .map((s) => (
                <div key={s.id} className="subdimension">
                  <h4>{s.name}</h4>
                  <div className="card-grid">{measured.filter((x) => x.sub === s.name).map(card)}</div>
                </div>
              ))
          )}
          {(missing.length > 0 || noMetric.length > 0) && (
            <Fold className="missing" summary={`Falta por medir (${missing.length + noMetric.length})`} openWhen={asked && missing.includes(asked) ? asked.c.key : undefined}>
              {noMetric.map((s) => (
                <p key={s.id} className="small">
                  <strong>{s.name}</strong>: sin métrica en el catálogo.{" "}
                  <button type="button" className="link-text" onClick={props.onCreateMetric}>
                    Crear métrica propia
                  </button>
                </p>
              ))}
              <div className="card-grid">{missing.map(card)}</div>
            </Fold>
          )}
        </div>
      )}
    </section>
  );
}
