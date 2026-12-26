import { useState } from "react";
import { errorMessage } from "../../ipc/api";
import type { MealTime } from "../../ipc/bindings/MealTime";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import { addDays, dayLabel } from "../../shared/dates";
import { servingsText } from "./labels";

/** Day and meal for a dish. The servings are the closest to the target of that meal. */
export function PlanForm(props: { today: string; meals: MealTime[]; onPlan: (date: string, slot: number) => Promise<PlannedMeal>; onOpenWeek: () => void }) {
  const { today, meals } = props;
  const [date, setDate] = useState(today);
  const [slot, setSlot] = useState(0);
  const [done, setDone] = useState<PlannedMeal>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const dayName = (d: string, i: number) => (i === 0 ? "Hoy" : i === 1 ? "Mañana" : dayLabel(d));
  if (done)
    return (
      <p className="banner banner-ok" role="status">
        Puesta el {dayLabel(done.date)}, {done.slot_name.toLowerCase()}, {servingsText(done.servings)}.{" "}
        <button type="button" className="link-text" onClick={props.onOpenWeek}>
          Ver la semana
        </button>
      </p>
    );
  return (
    <form
      className="dish-form"
      aria-label="Ponerla en la semana"
      onSubmit={(e) => {
        e.preventDefault();
        setBusy(true);
        setError(undefined);
        props.onPlan(date, slot).then(setDone, (err) => {
          setError(errorMessage(err));
          setBusy(false);
        });
      }}
    >
      <label>
        Día
        <select value={date} onChange={(e) => setDate(e.target.value)}>
          {Array.from({ length: 7 }, (_, i) => addDays(today, i)).map((d, i) => (
            <option key={d} value={d}>
              {dayName(d, i)}
            </option>
          ))}
        </select>
      </label>
      <label>
        Comida
        <select value={slot} onChange={(e) => setSlot(Number(e.target.value))}>
          {meals.map((m, i) => (
            <option key={`${i}-${m.name}`} value={i}>
              {m.name}
            </option>
          ))}
        </select>
      </label>
      <button type="submit" className="btn btn-primary" disabled={busy || meals.length === 0}>
        Ponerla
      </button>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}
