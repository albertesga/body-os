// One amount per day of the week against its target. Eaten and planned are told apart by a
// pattern, not only by colour; the day under the pointer or the focus is read below, and the
// same numbers are in a table.
import { useId, useState } from "react";
import type { DayAmount } from "../../ipc/bindings/DayAmount";
import { capitalize } from "../../shared/capitalize";
import { dayLabel, weekdayName } from "../../shared/dates";
import { Fold } from "../../shared/Fold";
import { differenceText, eatenText, plannedText, totalOf, totalText } from "./dayAmount";
import { roundText } from "./labels";

export type BarDay = { date: string; amount: DayAmount };

export function WeekBars(props: { title: string; unit: string; days: BarDay[]; today: string; /** Everything about the day read below. */ onOpen?: (date: string) => void }) {
  const { title, unit, days, today } = props;
  const id = useId();
  const [picked, setPicked] = useState<string>();
  const targets = days.map((d) => d.amount.target).filter((t) => t !== null);
  const top = Math.max(1, ...targets, ...days.map((d) => totalOf(d.amount) ?? 0)) * 1.08;
  const up = (n: number | null) => `${((n ?? 0) / top) * 100}%`;
  const day = days.find((d) => d.date === picked) ?? days.find((d) => d.date === today) ?? days[0];
  const difference = day && differenceText(day.amount, unit);
  return (
    <section className="week-bars" aria-labelledby={id} data-module="food">
      <h2 id={id}>{title}</h2>
      <div className="bars-plot">
        {days.map((d) => (
          <button
            key={d.date}
            type="button"
            className="bars-day"
            aria-pressed={d.date === day?.date}
            aria-label={`${dayLabel(d.date)}: ${totalText(d.amount, unit)}`}
            onClick={() => setPicked(d.date)}
            onFocus={() => setPicked(d.date)}
            onPointerEnter={() => setPicked(d.date)}
          >
            <span className="bars-column">
              {!!d.amount.planned && <i data-planned="" style={{ height: up(d.amount.planned) }} />}
              {!!d.amount.eaten && <i style={{ height: up(d.amount.eaten) }} />}
              {d.amount.target !== null && <b style={{ bottom: up(d.amount.target) }} />}
            </span>
            <span className="bars-value">
              {totalOf(d.amount) === null ? "—" : roundText(totalOf(d.amount)!)}
              {(d.amount.eaten_partial || d.amount.planned_partial) && "*"}
            </span>
            <span className="bars-name" aria-current={d.date === today ? "date" : undefined}>
              {weekdayName(d.date).slice(0, 3)}
            </span>
          </button>
        ))}
      </div>
      <ul className="bars-legend" aria-hidden="true">
        <li>
          <i /> Comido
        </li>
        <li>
          <i data-planned="" /> Planificado
        </li>
        <li>
          <b /> Objetivo
        </li>
      </ul>
      {day && (
        <p role="status">
          <strong>
            {capitalize(dayLabel(day.date))}: {totalText(day.amount, unit)}
          </strong>
          {difference && `, ${difference}`}. Comido: {eatenText(day.amount, unit)}. Planificado: {plannedText(day.amount, unit)}.
        </p>
      )}
      {day && props.onOpen && (
        <button type="button" className="btn week-day" onClick={() => props.onOpen!(day.date)}>
          Ver {day.date === today ? "hoy" : `el ${dayLabel(day.date)}`} entero
        </button>
      )}
      {days.some((d) => d.amount.eaten_partial || d.amount.planned_partial) && <p className="muted small">* Suma parcial: falta el dato de algún alimento, así que el valor real es mayor.</p>}
      <Fold summary="Ver los números">
        <table className="bars-table">
          <thead>
            <tr>
              <th scope="col">Día</th>
              <th scope="col">Comido</th>
              <th scope="col">Planificado</th>
              <th scope="col">Objetivo</th>
            </tr>
          </thead>
          <tbody>
            {days.map((d) => (
              <tr key={d.date}>
                <th scope="row">{dayLabel(d.date)}</th>
                <td>{eatenText(d.amount, unit)}</td>
                <td>{plannedText(d.amount, unit)}</td>
                <td>{d.amount.target === null ? "sin objetivo" : `${roundText(d.amount.target)} ${unit}`}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </Fold>
    </section>
  );
}
