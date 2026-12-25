// How the day is shared among the meals, and the variety the user wants.
import { useState } from "react";
import type { FoodTargets } from "../../../ipc/bindings/food/FoodTargets";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { roundText } from "../labels";

const MIN_PCT = 5;
const REPEATS = [1, 2, 3, 4, 5, 6, 7];
/** Vegetables, fruit, cereals, legumes, foods with protein and fats. */
const GROUPS = [1, 2, 3, 4, 5, 6];

export function SharesPanel() {
  const { data, error } = useLoad(foodApi.getTargets);
  const [fresh, setFresh] = useState<FoodTargets>();
  const t = fresh ?? data;
  return (
    <section className="learn-data" aria-labelledby="food-shares">
      <h2 id="food-shares">Reparto y variedad</h2>
      <Problem text={error} />
      {t && t.meals.length > 0 && <Shares key={t.meals.map((m) => m.pct).join()} targets={t} onSaved={setFresh} />}
      {t && <Variety targets={t} onSaved={setFresh} />}
    </section>
  );
}

type PartProps = { targets: FoodTargets; onSaved: (t: FoodTargets) => void };

function Shares({ targets: t, onSaved }: PartProps) {
  const [pct, setPct] = useState(t.meals.map((m) => m.pct));
  const { busy, error, act } = useAct();
  const total = pct.reduce<number>((n, x) => n + (x ?? 0), 0);
  const whole = Math.abs(total - 100) < 0.05;
  const small = pct.some((x) => x === null || x < MIN_PCT);
  return (
    <section>
      <h3>Qué parte del día lleva cada comida</h3>
      <form
        className="mini-form"
        aria-label="Reparto entre comidas"
        onSubmit={(e) => {
          e.preventDefault();
          void act(() => foodApi.saveMealShares(pct.map((x) => x ?? 0)), onSaved);
        }}
      >
        <div className="pair">
          {t.meals.map((m, i) => (
            <AmountField
              key={i}
              label={m.name}
              unit="%"
              value={pct[i] ?? null}
              hint={t.energy_kcal !== null && pct[i] ? `${roundText((t.energy_kcal * pct[i]!) / 100)} kcal` : undefined}
              onChange={(n) => setPct(pct.map((x, j) => (j === i ? n : x)))}
            />
          ))}
        </div>
        <p role="status">
          Suman {roundText(total)} %.{!whole && (total > 100 ? ` Sobran ${roundText(total - 100)}.` : ` Faltan ${roundText(100 - total)}.`)}
          {whole && small && ` Cada comida lleva al menos el ${MIN_PCT} %.`}
        </p>
        <p className="muted small">Lo usan las propuestas siguientes. Lo ya planificado no cambia.</p>
        <Problem text={error} />
        <button type="submit" className="btn" disabled={busy || !whole || small}>
          Guardar el reparto
        </button>
      </form>
    </section>
  );
}

function Variety({ targets: t, onSaved }: PartProps) {
  const { busy, error, act } = useAct();
  const save = (patch: Partial<FoodTargets["variety"]>) => void act(() => foodApi.saveRules(t.training, { ...t.variety, ...patch }), onSaved);
  const field = (label: string, value: number | null, all: number[], text: (n: number) => string, on: (n: number | null) => void) => (
    <label>
      {label}
      <select value={value ?? ""} disabled={busy} onChange={(e) => on(e.target.value ? Number(e.target.value) : null)}>
        <option value="">Me da igual</option>
        {[...new Set([...all, ...(value === null ? [] : [value])])].map((n) => (
          <option key={n} value={n}>
            {text(n)}
          </option>
        ))}
      </select>
    </label>
  );
  return (
    <section>
      <h3>Variedad</h3>
      <div className="dish-form">
        {field("El mismo plato en una semana", t.variety.max_repeats, REPEATS, (n) => (n === 1 ? "Una vez como mucho" : `${n} veces como mucho`), (max_repeats) => save({ max_repeats }))}
        {field("Tipos de alimento cada día", t.variety.min_groups, GROUPS, (n) => (n === 1 ? "Al menos 1" : `Al menos ${n}`), (min_groups) => save({ min_groups }))}
      </div>
      <Problem text={error} />
      <p className="muted small">Nutrición te lo dice cuando no se cumple. Tus comidas no cambian solas.</p>
    </section>
  );
}
