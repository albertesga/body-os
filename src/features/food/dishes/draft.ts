// A dish being edited. The amounts are worked out in Rust each time something changes.
import { useCallback, useState } from "react";
import type { BuilderIngredient } from "../../../ipc/bindings/food/BuilderIngredient";
import type { DishEvaluation } from "../../../ipc/bindings/food/DishEvaluation";
import type { MealDraft } from "../../../ipc/bindings/food/MealDraft";
import type { QuantityInput } from "../../../ipc/bindings/food/QuantityInput";
import type { QuantityUnit } from "../../../ipc/bindings/food/QuantityUnit";
import { foodApi } from "../../../ipc/foodApi";
import { useLoad } from "../../../shared/useLoad";
import { useSoon } from "../useSoon";

const quantity = (amount: number, unit: QuantityUnit, portionLabel: string | null = null): QuantityInput => ({
  amount,
  unit,
  portionLabel,
  measuredAs: "edible",
  labelNetG: null,
  labelDrainedG: null,
  weighedState: null,
  userYieldPct: null,
});
export const newIngredient = (foodId: string, amount: number, unit: QuantityUnit): BuilderIngredient => ({ foodId, quantity: quantity(amount, unit), role: null, allocation: [], locked: false });
export const emptyDraft = (): MealDraft => ({ format: "plate", servings: 1, ingredients: [], targets: [], marginPct: 5 });
/** The same ingredient with another amount or measure. */
export const withQuantity = (i: BuilderIngredient, amount: number, unit: QuantityUnit, portionLabel: string | null): BuilderIngredient => ({ ...i, quantity: quantity(amount, unit, portionLabel) });

/** The draft and its figures. `first` are the ones it came with, if they are known. */
export function useDraft(start: MealDraft, first?: DishEvaluation) {
  const [draft, setDraft] = useState(start);
  const soon = useSoon(draft);
  const load = useLoad(useCallback(() => (soon === start && first ? Promise.resolve(first) : foodApi.evaluateDish(soon)), [soon, start, first]));
  return { draft, setDraft, evaluation: load.data ?? first, error: load.error };
}

export const swapped = <T,>(all: T[], at: number, x: T) => all.map((y, i) => (i === at ? x : y));
