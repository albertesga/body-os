// The ingredients of a dish or of something eaten: amount, measure and what each one gives.
import type { ReactNode } from "react";
import type { BuilderIngredient } from "../../../ipc/bindings/food/BuilderIngredient";
import type { DishEvaluation } from "../../../ipc/bindings/food/DishEvaluation";
import type { DishLine } from "../../../ipc/bindings/food/DishLine";
import type { FoodHit } from "../../../ipc/bindings/food/FoodHit";
import { AmountField } from "../AmountField";
import { FoodPicker } from "../foods/FoodPicker";
import { portionLabelEs } from "../foods/portionLabel";
import { kcalText } from "../labels";
import { STATES, sumText } from "../toolLabels";
import { newIngredient, swapped, withQuantity } from "./draft";

const FIRST_AMOUNT = 100;

export function DraftLines(props: {
  ingredients: BuilderIngredient[];
  evaluation: DishEvaluation | undefined;
  /** Something already eaten can be anything. */
  any?: boolean;
  onChange: (all: BuilderIngredient[]) => void;
  onAdd?: (f: FoodHit) => void;
  onRemove?: (at: number) => void;
  /** More to do with one ingredient. */
  extra?: (at: number, line: DishLine) => ReactNode;
}) {
  const { ingredients, evaluation } = props;
  const lines = evaluation?.lines ?? [];
  const remove = props.onRemove ?? ((at: number) => props.onChange(ingredients.filter((_, i) => i !== at)));
  const add = props.onAdd ?? ((f: FoodHit) => props.onChange([...ingredients, newIngredient(f.id, FIRST_AMOUNT, f.unit)]));
  return (
    <>
      {ingredients.length > 0 && (
        <ul className="draft-lines" aria-label="Ingredientes">
          {ingredients.map((x, i) => {
            // While a change is on its way to Rust the lines may still be the previous ones.
            const line = lines[i]?.food_id === x.foodId ? lines[i] : lines.find((l) => l.food_id === x.foodId);
            const name = line?.name ?? "Ingrediente";
            const { quantity: q } = x;
            return (
              <li key={`${x.foodId}-${i}`}>
                <div>
                  <b>{name}</b>
                  <span>{line ? [line.state !== "unspecified" && STATES[line.state], kcalText(line.energy_kcal)].filter(Boolean).join(", ") : "…"}</span>
                  {line?.blocked && <span className="draft-warn">{line.blocked}</span>}
                </div>
                <AmountField quiet label={`Cantidad de ${name}`} value={q.amount} onChange={(n) => n !== null && n > 0 && props.onChange(swapped(ingredients, i, { ...x, quantity: { ...q, amount: n } }))} />
                <Measure name={name} line={line} ingredient={x} onChange={(y) => props.onChange(swapped(ingredients, i, y))} />
                <div className="draft-more">
                  {line && props.extra?.(i, line)}
                  <button type="button" className="link-btn" aria-label={`Quitar ${name}`} onClick={() => remove(i)}>
                    ×
                  </button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      <FoodPicker label="Añadir un ingrediente" any={props.any} onPick={add} />
    </>
  );
}

/** Grams, or one of the household measures its source gives. */
function Measure(props: { name: string; line: DishLine | undefined; ingredient: BuilderIngredient; onChange: (x: BuilderIngredient) => void }) {
  const { line, ingredient: x } = props;
  const { unit, portionLabel } = x.quantity;
  const base = line?.unit ?? "g";
  const own = unit === "portion" ? `p:${portionLabel}` : unit;
  // A portion label already seen, even if the source gives it twice.
  const portions = [...new Map((line?.portions ?? []).map((p) => [p.label, p])).values()];
  if (portions.length === 0 && unit === base) return <span className="draft-unit">{unit}</span>;
  const change = (to: string) => {
    const grams = line?.amount ?? x.quantity.amount;
    const portion = portions.find((p) => `p:${p.label}` === to);
    if (portion) props.onChange(withQuantity(x, Math.max(0.25, Math.round((grams / portion.gramWeight) * 4) / 4), "portion", portion.label));
    else props.onChange(withQuantity(x, Math.round(grams), base, null));
  };
  return (
    <select aria-label={`Medida de ${props.name}`} value={own} onChange={(e) => change(e.target.value)}>
      <option value={base}>{base}</option>
      {unit !== base && unit !== "portion" && <option value={unit}>{unit}</option>}
      {portions.map((p) => (
        <option key={p.label} value={`p:${p.label}`}>
          {portionLabelEs(p.label)} ({Math.round(p.gramWeight)} g)
        </option>
      ))}
    </select>
  );
}

/** What a serving gives, and which foods have no value. */
export function Sums({ evaluation: e, label }: { evaluation: DishEvaluation | undefined; label: string }) {
  if (!e) return null;
  const s = e.per_serving;
  const all = [
    { name: "Energía", sum: s.energy_kcal, unit: "kcal" },
    { name: "Proteína", sum: s.protein_g, unit: "g" },
    { name: "Hidratos", sum: s.carbs_g, unit: "g" },
    { name: "Grasa", sum: s.fat_g, unit: "g" },
    { name: "Fibra", sum: s.fiber_g, unit: "g" },
  ];
  return (
    <section className="sums" aria-label={label}>
      <h2>{label}</h2>
      <dl>
        {all.map((x) => (
          <div key={x.name}>
            <dt>{x.name}</dt>
            <dd>{sumText(x.sum, x.unit)}</dd>
          </div>
        ))}
      </dl>
      {all
        .filter((x) => x.sum.missing.length > 0)
        .map((x) => (
          <p key={x.name} className="muted small">
            {x.name}: sin dato de {x.sum.missing.join(", ")}.
          </p>
        ))}
    </section>
  );
}
