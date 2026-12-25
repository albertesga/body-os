// Evolución: averages of the days with something logged. No mark, no judgement and no empty
// charts.
import { useCallback, useState } from "react";
import type { FoodTrends } from "../../../ipc/bindings/food/FoodTrends";
import type { Period } from "../../../ipc/bindings/food/Period";
import type { TimesEaten } from "../../../ipc/bindings/food/TimesEaten";
import type { TrendPoint } from "../../../ipc/bindings/food/TrendPoint";
import { foodApi } from "../../../ipc/foodApi";
import { EmptyState } from "../../../app/EmptyState";
import { Picks, Problem } from "../../../shared/bits";
import { dayLabel } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { roundText } from "../labels";
import { countText, METRICS, shortDate } from "../toolLabels";

const PERIODS: { id: Period; label: string }[] = [
  { id: "days7", label: "7 días" },
  { id: "days30", label: "30 días" },
  { id: "days90", label: "3 meses" },
  { id: "months6", label: "6 meses" },
  { id: "year1", label: "1 año" },
  { id: "all", label: "Todo" },
];
const SHOWN = 8;

export function TrendsTab({ today }: { today: string }) {
  const [period, setPeriod] = useState<Period>("days30");
  const { data: t, error } = useLoad(useCallback(() => foodApi.getTrends(period, today), [period, today]));
  return (
    <>
      <div className="find">
        <Picks label="Periodo" value={period} onChange={setPeriod} options={PERIODS} />
      </div>
      <Problem text={error} />
      {!t && !error && <p className="loading">Cargando…</p>}
      {t && t.days_logged === 0 && <EmptyState title="Nada apuntado en ese periodo">Registra tus comidas con «Ya me la he comido» o con «Apuntar algo». Con el primer día apuntado sale la primera media.</EmptyState>}
      {t && t.days_logged > 0 && <Trends t={t} />}
    </>
  );
}

function Trends({ t }: { t: FoodTrends }) {
  return (
    <>
      <p className="lead">
        Del {shortDate(t.from)} al {shortDate(t.to)}. Apuntaste {countText(t.days_logged, "día", "días")} de {t.days}
        {t.days_incomplete > 0 && `, ${t.days_incomplete === 1 ? "1 incompleto" : `${t.days_incomplete} incompletos`}`}.
        {t.days_incomplete > 0 && " En ellos falta algo por apuntar, así que la media se queda corta."}
      </p>
      <section aria-label="Media al día">
        <h2>Media de {t.days_logged === 1 ? "ese día" : `esos ${t.days_logged} días`}</h2>
        <dl className="averages">
          {t.averages
            .filter((a) => a.value !== null)
            .map((a) => {
              const { label, unit } = METRICS[a.metric];
              return (
                <div key={a.metric}>
                  <dt>{label}</dt>
                  <dd>
                    {a.partial && <small>al menos </small>}
                    {roundText(a.value!)} {unit}
                  </dd>
                  {a.target !== null && (
                    <dd className="muted">
                      Objetivo: {roundText(a.target)} {unit}
                    </dd>
                  )}
                </div>
              );
            })}
        </dl>
      </section>
      <div className="bars-pair">
        <TrendBars title="Energía" unit="kcal" points={t.points} byWeek={t.by_week} of={(p) => p.energy_kcal} />
        <TrendBars title="Proteína" unit="g" points={t.points} byWeek={t.by_week} of={(p) => p.protein_g} />
      </div>
      {t.near.length > 0 && (
        <section aria-label="Cerca de tus objetivos">
          <h2>Cerca de tus objetivos</h2>
          <p className="muted">Cerca es a un {roundText(t.tolerance_pct)} % o menos. Solo cuentan los días completos.</p>
          <table className="bars-table">
            <thead>
              <tr>
                <th scope="col">Objetivo</th>
                <th scope="col">Cerca</th>
                <th scope="col">Por debajo</th>
                <th scope="col">Por encima</th>
              </tr>
            </thead>
            <tbody>
              {t.near.map((n) => (
                <tr key={n.metric}>
                  <th scope="row">{METRICS[n.metric].label}</th>
                  <td>
                    {n.near} de {countText(n.days, "día", "días")}
                  </td>
                  <td>{n.below}</td>
                  <td>{n.above}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      <div className="bars-pair">
        <Repeated title="Lo que más repites" list={t.dishes} />
        <Repeated title="Los alimentos más repetidos" list={t.foods} />
      </div>
    </>
  );
}

function Repeated({ title, list }: { title: string; list: TimesEaten[] }) {
  if (list.length === 0) return null;
  return (
    <section aria-label={title}>
      <h2>{title}</h2>
      <ul className="rows">
        {list.slice(0, SHOWN).map((x) => (
          <li key={x.name} className="row-line">
            <b>{x.name}</b>
            <em>{countText(x.times, "vez", "veces")}</em>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** One column per day or per week. A day without anything logged leaves its place empty. */
function TrendBars(props: { title: string; unit: string; points: TrendPoint[]; byWeek: boolean; of: (p: TrendPoint) => number | null }) {
  const { unit, points, of, byWeek } = props;
  const [at, setAt] = useState<number>();
  const values = points.map(of);
  const known = values.filter((v) => v !== null);
  if (known.length < 2) return null;
  const top = Math.max(1, ...known) * 1.05;
  const name = (p: TrendPoint) => (byWeek ? `Semana del ${dayLabel(p.date)}` : dayLabel(p.date));
  const text = (i: number) => (values[i] === null ? "sin apuntar" : `${points[i]!.partial ? "al menos " : ""}${roundText(values[i]!)} ${unit}`);
  const lastKnown = values.findLastIndex((v) => v !== null);
  const shown = at ?? lastKnown;
  return (
    <section className="trend" aria-label={props.title}>
      <h2>
        {props.title}
        {byWeek && ", media por semana"}
      </h2>
      <p className="trend-now">
        <strong>{text(shown)}</strong> {name(points[shown]!)}
      </p>
      <div className="trend-plot" style={{ gridTemplateColumns: `repeat(${points.length}, minmax(0, 1fr))` }} role="img" aria-label={`${props.title}: de ${roundText(Math.min(...known))} a ${roundText(Math.max(...known))} ${unit}`} onPointerLeave={() => setAt(undefined)}>
        {points.map((p, i) => (
          <span key={p.date} data-on={i === shown || undefined} onPointerEnter={() => setAt(i)}>
            <i style={{ height: `${((values[i] ?? 0) / top) * 100}%` }} />
          </span>
        ))}
      </div>
      <p className="trend-ends" aria-hidden="true">
        <span>{shortDate(points[0]!.date)}</span>
        <span>{shortDate(points.at(-1)!.date)}</span>
      </p>
      <Fold summary="Ver los números">
        <table className="bars-table">
          <tbody>
            {points.map((p, i) => (
              <tr key={p.date}>
                <th scope="row">{name(p)}</th>
                <td>{text(i)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Fold>
    </section>
  );
}
