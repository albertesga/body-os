// The same meal on other days, in its own moment of the day. What is already there is said
// before it is changed.
import { useState } from "react";
import type { PlannedMeal } from "../../../ipc/bindings/PlannedMeal";
import type { RepeatedMeal } from "../../../ipc/bindings/food/RepeatedMeal";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { addDays, dayLabel } from "../../../shared/dates";
import { Layer } from "../../../shared/Layer";
import { Chip } from "../../onboarding/steps";
import { servingsText } from "../labels";
import { countText, listText } from "../toolLabels";

const DAYS = 14;

export function RepeatLayer(props: { meal: PlannedMeal; today: string; onClose: () => void; onChanged: () => void }) {
  const { meal: m, today } = props;
  const first = m.date >= today ? addDays(m.date, 1) : today;
  const days = Array.from({ length: DAYS }, (_, i) => addDays(first, i));
  const [on, setOn] = useState<string[]>([]);
  const [done, setDone] = useState<RepeatedMeal>();
  const { busy, error, act } = useAct();
  const repeat = (dates: string[], replace: boolean) =>
    void act(
      () => foodApi.repeatMeal(m.id, dates, replace, today),
      (r) => {
        setDone(r);
        setOn([]);
        props.onChanged();
      },
    );
  const slot = m.slot_name.toLowerCase();
  const put = done ? done.created + done.replaced : 0;
  return (
    <Layer label={`Repetir ${m.name}`} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <h1>¿Qué días más?</h1>
        <p className="lead">
          {m.name}, {servingsText(m.servings)}, en {slot}.
        </p>
        <Problem text={error} />
        {done && put > 0 && (
          <p className="banner banner-ok" role="status">
            Puesta en {countText(put, "día", "días")}.
          </p>
        )}
        {done && done.kept.length > 0 ? (
          <section aria-label="Días ocupados">
            <p>
              {listText(done.kept.map(dayLabel))}: ya hay algo en {slot}. {done.kept.length === 1 ? "Se ha quedado como estaba." : "Se han quedado como estaban."}
            </p>
            <div className="row">
              <button type="button" className="btn" disabled={busy} onClick={() => repeat(done.kept, true)}>
                Cambiar lo que esté pendiente
              </button>
              <button type="button" className="btn btn-primary" onClick={props.onClose}>
                Dejarlo así
              </button>
            </div>
          </section>
        ) : (
          <form
            className="mini-form"
            aria-label="Días"
            onSubmit={(e) => {
              e.preventDefault();
              repeat(on, false);
            }}
          >
            <div className="chips" role="group" aria-label="Días">
              {days.map((d) => (
                <Chip key={d} pressed={on.includes(d)} onClick={() => setOn(on.includes(d) ? on.filter((x) => x !== d) : [...on, d].sort())}>
                  {dayLabel(d)}
                </Chip>
              ))}
            </div>
            <button type="submit" className="btn btn-primary" disabled={busy || on.length === 0}>
              Repetirla
            </button>
          </form>
        )}
      </div>
    </Layer>
  );
}
