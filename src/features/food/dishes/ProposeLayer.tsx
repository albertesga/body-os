// New dishes worked out from what the user asks for. They are a calculation, not a recipe
// somebody has cooked, and the screen says so.
import { useEffect, useRef, useState } from "react";
import type { DishPriority } from "../../../ipc/bindings/food/DishPriority";
import type { DishProposals } from "../../../ipc/bindings/food/DishProposals";
import type { FoodHit } from "../../../ipc/bindings/food/FoodHit";
import type { ProposedDish } from "../../../ipc/bindings/food/ProposedDish";
import type { MealTime } from "../../../ipc/bindings/MealTime";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Layer } from "../../../shared/Layer";
import { AmountField } from "../AmountField";
import { FoodPicker } from "../foods/FoodPicker";
import { fineText, moneyText, PRIORITIES, sumText } from "../toolLabels";

export function ProposeLayer(props: { meals: MealTime[]; onOpen: (d: ProposedDish) => void; onClose: () => void }) {
  const { meals } = props;
  const [slot, setSlot] = useState(Math.min(1, meals.length - 1));
  const [priority, setPriority] = useState<DishPriority>("balanced");
  const [foods, setFoods] = useState<FoodHit[]>([]);
  const [minutes, setMinutes] = useState<number | null>(null);
  const [cost, setCost] = useState<number | null>(null);
  const [round, setRound] = useState(0);
  const [found, setFound] = useState<DishProposals>();
  const { busy, error, act } = useAct();
  const results = useRef<HTMLHeadingElement>(null);
  // They come below the form: without this, in a low window nothing seems to happen.
  useEffect(() => {
    if (!found) return;
    results.current?.focus({ preventScroll: true });
    results.current?.scrollIntoView?.({ block: "start" });
  }, [found]);
  const ask = (next: number) => {
    setRound(next);
    void act(() => foodApi.proposeDishes({ slot, priority, food_ids: foods.map((f) => f.id), max_minutes: minutes === null ? null : Math.round(minutes), max_cost: cost, round: next }), setFound);
  };
  const reset = <T,>(set: (x: T) => void) => {
    return (x: T) => {
      set(x);
      setFound(undefined);
    };
  };
  return (
    <Layer label="Proponme un plato" onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <h1>Proponme un plato</h1>
        <form
          className="mini-form"
          aria-label="Qué plato quieres"
          onSubmit={(e) => {
            e.preventDefault();
            ask(0);
          }}
        >
          <Picks label="Para qué comida" value={slot} onChange={reset(setSlot)} options={meals.map((m, i) => ({ id: i, label: m.name }))} />
          <Picks label="Qué es lo primero" value={priority} onChange={reset(setPriority)} options={(Object.keys(PRIORITIES) as DishPriority[]).map((id) => ({ id, label: PRIORITIES[id] }))} />
          <div className="pair">
            <AmountField label="Minutos como mucho" hint="Cuentan los que hayas escrito en cada alimento" value={minutes} onChange={reset(setMinutes)} />
            <AmountField label="Gasto por ración como mucho" hint="Con tus precios" value={cost} onChange={reset(setCost)} />
          </div>
          {foods.length > 0 && (
            <ul className="pills" aria-label="Tiene que llevar">
              {foods.map((f) => (
                <li key={f.id}>
                  {f.name}
                  <button type="button" aria-label={`Quitar ${f.name}`} onClick={() => reset(setFoods)(foods.filter((x) => x.id !== f.id))}>
                    ×
                  </button>
                </li>
              ))}
            </ul>
          )}
          <FoodPicker label="Que lleve" onPick={(f) => !foods.some((x) => x.id === f.id) && reset(setFoods)([...foods, f])} />
          <button type="submit" className="btn btn-primary" disabled={busy}>
            {busy ? "Buscando…" : "Ver propuestas"}
          </button>
        </form>
        <Problem text={error} />
        {found && (
          <section aria-label="Propuestas">
            <h2 ref={results} tabIndex={-1}>
              {found.dishes.length === 0 ? "Ningún plato cumple todo" : "Propuestas"}
            </h2>
            {found.reasons.map((r) => (
              <p key={r}>{r}</p>
            ))}
            {found.dishes.length > 0 && <p className="muted">Las cantidades salen de un cálculo. No es una receta probada: ajústala a tu gusto.</p>}
            <ul className="rows proposals">
              {found.dishes.map((d) => (
                <li key={d.name}>
                  <button type="button" onClick={() => props.onOpen(d)}>
                    <b>{d.name}</b>
                    <span>
                      {d.evaluation.lines.map((l) => `${fineText(Math.round(l.amount))} ${l.unit} de ${l.name.toLowerCase()}`).join(", ")}
                      <br />
                      {sumText(d.evaluation.per_serving.energy_kcal, "kcal")}, {sumText(d.evaluation.per_serving.protein_g, "g")} de proteína
                      {d.minutes !== null ? `, ${Math.round(d.minutes)} min` : minutes !== null && ", sin todos los minutos"}
                      {d.cost !== null ? `, ${moneyText(d.cost, found.currency)} por ración` : cost !== null && ", sin todos los precios"}
                    </span>
                    <em>Abrir</em>
                  </button>
                </li>
              ))}
            </ul>
            {found.dishes.length > 0 && (
              <button type="button" className="btn" disabled={busy} onClick={() => ask(round + 1)}>
                Ver otros
              </button>
            )}
          </section>
        )}
      </div>
    </Layer>
  );
}
