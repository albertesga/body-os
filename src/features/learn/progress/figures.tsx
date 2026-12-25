// The figures of a period, of Avance and of the reports: how many, and how many of how many.
// Something without data says so; it is never a zero.
import type { DomainAnalytics } from "../../../ipc/bindings/learn/DomainAnalytics";
import type { Indicator } from "../../../ipc/bindings/learn/Indicator";
import type { ProportionComparison } from "../../../ipc/bindings/learn/ProportionComparison";
import { durationText } from "../../../shared/dates";
import { Bar } from "../Bar";

const SINGULAR: Record<string, string> = { tarjetas: "tarjeta", repasos: "repaso", veces: "vez", sesiones: "sesión", días: "día" };
const amount = (n: number, unit: string) => (unit === "min" ? durationText(n) : `${n} ${n === 1 ? (SINGULAR[unit] ?? unit) : unit}`);

const isEmpty = ({ value: v }: Indicator) => v.type === "no_data" || (v.type === "proportion" && v.comparison.currentN === 0 && v.comparison.previousN === 0) || (v.type === "count" && v.current === 0 && !v.previous);

/** What can be said about a change. Nothing, unless there are enough answers on both sides. */
export function changeText(c: ProportionComparison): string {
  const before = `${c.previousSuccesses} de ${c.previousN}`;
  if (c.currentN === 0) return `Sin respuestas ahora; antes, ${before}.`;
  if (c.previousN === 0) return "Antes no hay respuestas con las que comparar.";
  switch (c.trend) {
    case "improvement":
      return `Mejor que antes, que fueron ${before}.`;
    case "decline":
      return `Menos que antes, que fueron ${before}.`;
    case "no_detectable_change":
      return `Más o menos igual que antes, que fueron ${before}.`;
    default:
      return `Antes, ${before}. Aún no se puede saber si ha cambiado: hacen falta al menos ${c.minObservations} respuestas en cada periodo.`;
  }
}

function Rate({ label, about, c }: { label: string; about?: string; c: ProportionComparison }) {
  return (
    <li>
      <span>
        <b>{label}</b>
        {about}
      </span>
      <strong>{c.currentN === 0 ? "Sin datos" : `${c.currentSuccesses} de ${c.currentN}`}</strong>
      {c.currentN > 0 && <Bar value={c.currentSuccesses} of={c.currentN} />}
      <p>{changeText(c)}</p>
    </li>
  );
}

function Figure({ i }: { i: Indicator }) {
  const v = i.value;
  if (v.type === "proportion") return <Rate label={i.label} about={i.description} c={v.comparison} />;
  if (v.type === "no_data") return null;
  return (
    <li>
      <span>
        <b>{i.label}</b>
        {i.description}
      </span>
      <strong>{amount(v.current, i.unit)}</strong>
      {v.previous !== null && <p>Antes, {amount(v.previous, i.unit)}.</p>}
    </li>
  );
}

/** Each kind of evidence apart: seen, remembered, used and time. They are never added up. */
export function DomainFigures({ data: d }: { data: DomainAnalytics }) {
  const all = d.groups.flatMap((g) => g.indicators);
  const empty = all.filter(isEmpty);
  if (empty.length === all.length && d.practiceByDimension.length === 0 && d.rubrics.length === 0) return <p>No hay datos de {d.domainName} en este periodo.</p>;
  return (
    <>
      <div className="figures">
        {d.groups
          .filter((g) => !g.indicators.every(isEmpty))
          .map((g) => (
            <section key={g.kind} aria-label={g.title}>
              <h3>{g.title}</h3>
              <ul>
                {g.indicators
                  .filter((i) => !isEmpty(i))
                  .map((i) => (
                    <Figure key={i.key} i={i} />
                  ))}
              </ul>
            </section>
          ))}
        {d.practiceByDimension.length > 0 && (
          <section aria-label="Lo que has practicado">
            <h3>Lo que has practicado</h3>
            <ul>
              {d.practiceByDimension.map((x) => (
                <Rate key={x.dimensionKey} label={x.label} c={x.comparison} />
              ))}
            </ul>
          </section>
        )}
        {d.rubrics.length > 0 && (
          <section aria-label="Cómo te has valorado">
            <h3>Cómo te has valorado</h3>
            <ul>
              {d.rubrics.map((r) => (
                <li key={r.dimensionKey}>
                  <span>
                    <b>{r.dimensionLabel}</b>
                    {r.n === 1 ? "Una valoración" : `${r.n} valoraciones`}
                  </span>
                  <ol className="bands" aria-label={r.bands.map((n, i) => `${BANDS[i]}, ${n}`).join("; ")}>
                    {r.bands.map((n, i) => (
                      <li key={i} aria-hidden="true">
                        {/* The height grows with how many there are. */}
                        <i style={{ height: `${(n / Math.max(...r.bands, 1)) * 44}px` }} />
                        <small>{n}</small>
                      </li>
                    ))}
                  </ol>
                  <p>De lo más flojo a lo mejor.</p>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>
      {empty.length > 0 && <p className="muted">Sin datos en este periodo: {empty.map((i) => i.label.toLowerCase()).join(", ")}.</p>}
    </>
  );
}
const BANDS = ["Muy flojo", "Flojo", "Regular", "Bien", "Muy bien"];
