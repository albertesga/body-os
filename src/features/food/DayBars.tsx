import type { DayAmount } from "../../ipc/bindings/DayAmount";
import { eatenText, plannedText, totalOf } from "./dayAmount";
import { roundText } from "./labels";

/** Energy and protein of a day: solid what was eaten, striped what is still planned. The
 * text says the same. */
export function DayBars(props: { energy: DayAmount; protein: DayAmount }) {
  const bar = (label: string, a: DayAmount, unit: string) => {
    const full = Math.max(a.target ?? 0, totalOf(a) ?? 0) || 1;
    return (
      <div className="day-bar">
        <p>
          <span>{label}</span>
          <span>
            {eatenText(a, unit)}
            {a.target !== null && ` de ${roundText(a.target)}`}
          </span>
        </p>
        <span className="bar-track" aria-hidden="true">
          <i style={{ width: `${((a.eaten ?? 0) / full) * 100}%` }} />
          <i data-planned="" style={{ width: `${((a.planned ?? 0) / full) * 100}%` }} />
        </span>
        {(a.planned === null || a.planned > 0) && <small>Y {plannedText(a, unit)} en lo que queda planificado</small>}
      </div>
    );
  };
  return (
    <div className="day-bars" data-module="food">
      {bar("Energía", props.energy, "kcal")}
      {bar("Proteína", props.protein, "g")}
    </div>
  );
}
