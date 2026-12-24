import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import type { SeriesPoint } from "../../ipc/bindings/SeriesPoint";
import type { Summary } from "../../ipc/bindings/Summary";
import type { SummaryItem } from "../../ipc/bindings/SummaryItem";
import { Fold } from "../../shared/Fold";
import { TARGET_STATE_LABELS, VERDICT_SHORT, classLabel, fmt, fmtDay } from "./labels";

type Cards = Map<string, MetricCard>;

const span = (from: SeriesPoint | null, to: SeriesPoint | null, unit: DisplayUnit, step?: number) =>
  from && to ? `${fmt(from.value, unit, step)} → ${fmt(to.value, unit, step)} (${fmtDay(from.on)} → ${fmtDay(to.on)})` : "";

function Item(props: { item: SummaryItem; cards: Cards; onOpen: (key: string) => void }) {
  const i = props.item;
  const card = props.cards.get(i.card_key);
  const step = card?.display_step_si;
  const training = i.card_key.startsWith("training:");
  const towardTarget = card?.direction === "neutral";
  const why =
    training && i.trend?.recent_best != null && i.trend.earlier_best != null
      ? `mejor 1RM estimado de las 3 últimas sesiones ${fmt(i.trend.recent_best, "kg", step)} frente a ${fmt(i.trend.earlier_best, "kg", step)} antes`
      : span(i.from, i.to, i.display_unit, step);
  return (
    <li>
      <button type="button" className="link-text" onClick={() => props.onOpen(i.card_key)}>
        {i.name}
      </button>{" "}
      <span className="small">
        {why}
        {towardTarget && card ? ` · ${classLabel(card).toLowerCase()}` : ""}
      </span>
      <span className="muted small"> · {training ? "entrenamiento: sin dato de fiabilidad" : VERDICT_SHORT[i.verdict]}</span>
    </li>
  );
}

/** Five descriptive lists. They are never counted into a score. */
export function SummaryPanel(props: { summary: Summary; cards: Cards; onOpen: (key: string) => void }) {
  const s = props.summary;
  const list = (title: string, items: SummaryItem[], empty: string) => (
    <section className="summary-list" aria-label={title} data-empty={items.length === 0 || undefined}>
      <h3>{title}</h3>
      {items.length === 0 ? (
        <p className="muted small">{empty}</p>
      ) : (
        <ul>
          {items.map((i) => (
            <Item key={i.card_key} item={i} cards={props.cards} onOpen={props.onOpen} />
          ))}
        </ul>
      )}
    </section>
  );
  return (
    <section className="summary" aria-labelledby="summary-title">
      <h2 id="summary-title">Qué ha cambiado</h2>
      <div className="summary-grid">
        {list("Qué ha mejorado", s.improved, "Nada en este periodo.")}
        {list("Qué se ha mantenido", s.maintained, "Nada en este periodo.")}
        {list("Qué ha empeorado", s.worsened, "Nada en este periodo.")}
        {s.neutral_changes.length > 0 && list("Cambios sin sentido de mejora", s.neutral_changes, "")}
        <section className="summary-list" aria-label="Objetivos cerca">
          <h3>Qué objetivos están cerca</h3>
          {s.targets_near.length === 0 ? (
            <p className="muted small">Ningún objetivo al 80 % o más del camino (umbral de la app, sin referencia).</p>
          ) : (
            <ul>
              {s.targets_near.map((t) => (
                <li key={t.card_key}>
                  <button type="button" className="link-text" onClick={() => props.onOpen(t.card_key)}>
                    {t.name}
                  </button>{" "}
                  <span className="small">
                    {t.current ? fmt(t.current.value, t.display_unit, props.cards.get(t.card_key)?.display_step_si) : "—"} · objetivo{" "}
                    {fmt(t.status.target.value_si, t.display_unit, props.cards.get(t.card_key)?.display_step_si)} · {TARGET_STATE_LABELS[t.status.state]} (
                    {t.status.progress_pct} % del camino)
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>
        <section className="summary-list" aria-label="Falta por medir">
          <h3>Qué falta por medir</h3>
          <details>
            <summary>{s.not_measured.length} métricas o apartados sin dato en el periodo</summary>
            <ul className="small">
              {s.not_measured.map((m) => (
                <li key={`${m.subdimension}-${m.metric_id ?? "none"}`}>
                  {m.card_key ? (
                    <button type="button" className="link-text" onClick={() => props.onOpen(m.card_key!)}>
                      {m.name}
                    </button>
                  ) : m.metric_id ? (
                    m.name
                  ) : (
                    `${m.name}: sin métrica en el catálogo`
                  )}
                </li>
              ))}
            </ul>
          </details>
        </section>
      </div>
      <Fold summary="Cómo se decide cada lista">
        <p className="muted small">
          Según la dirección del último cambio; en fuerza de entrenamiento, la mejor de las 3 últimas sesiones frente a la mejor anterior. Cada
          elemento dice si el cambio supera el error de medición o si no hay dato de fiabilidad para saberlo. Peso, cintura y FC en reposo solo
          cuentan como mejora o empeoramiento respecto a un objetivo tuyo. «Cerca» es el 80 % o más del camino desde el valor al fijarlo: umbral de
          la app, sin referencia científica.
        </p>
      </Fold>
    </section>
  );
}
