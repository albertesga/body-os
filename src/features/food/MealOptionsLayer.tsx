// Recipes for one meal of the day: the ones closest to its target first, as Rust sorts them.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { DishCard } from "./DishCard";
import { kcalText, servingsText } from "./labels";

/** Changes the recipe of a planned meal; its day and its hour stay. */
export function MealOptionsLayer(props: { meal: PlannedMeal; onClose: () => void; onChanged: (m: PlannedMeal) => void }) {
  const { meal } = props;
  const { data, error: loadError } = useLoad(useCallback(() => api.listMealOptions(meal.slot), [meal.slot]));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const options = data?.filter((o) => o.recipe.id !== meal.recipe_id);

  const pick = async (recipe_id: string) => {
    setBusy(true);
    setError(undefined);
    try {
      props.onChanged(await api.planRecipe({ date: meal.date, slot: meal.slot, recipe_id, servings: null, start_min: null, replace_id: meal.id }));
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  return (
    <Layer label={`Cambiar ${meal.name}`} onClose={props.onClose}>
      <div className="page-pad">
        <header className="page-head">
          <h1>¿Qué pones en su lugar?</h1>
        </header>
        {(error ?? loadError) && (
          <p className="banner banner-error" role="alert">
            {error ?? loadError}
          </p>
        )}
        {!options && !loadError && <p className="loading">Cargando…</p>}
        {options?.length === 0 && <p>No hay más recetas que encajen en esta comida.</p>}
        <ul className="dishes">
          {options?.map((o) => (
            <li key={o.recipe.id}>
              <DishCard
                name={o.recipe.name}
                photo={o.recipe.photo}
                note={`${o.recipe.minutes} min, ${servingsText(o.servings)}, ${kcalText(o.energy_kcal)}`}
                tag={o.recipe.preference === "favorite" ? "Preferida" : undefined}
                disabled={busy}
                onClick={() => void pick(o.recipe.id)}
              />
            </li>
          ))}
        </ul>
      </div>
    </Layer>
  );
}
