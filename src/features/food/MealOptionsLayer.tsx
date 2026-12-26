// What to put in one meal of the day: recipes or dishes of the user, the ones closest to its
// target first, as Rust sorts them.
import { useCallback, useState } from "react";
import { api } from "../../ipc/api";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import { foodApi } from "../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../shared/bits";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { DishCard } from "./DishCard";
import { kcalText, servingsText } from "./labels";

type Kind = "recipes" | "dishes";
type Props = { meal: PlannedMeal; onClose: () => void; onChanged: (m: PlannedMeal) => void };

/** Changes the dish of a planned meal; its day and its hour stay. */
export function MealOptionsLayer(props: Props) {
  const { meal } = props;
  const [kind, setKind] = useState<Kind>("recipes");
  return (
    <Layer label={`Cambiar ${meal.name}`} onClose={props.onClose}>
      <div className="page-pad">
        <header className="page-head">
          <h1>¿Qué pones en su lugar?</h1>
        </header>
        <div className="find">
          <Picks
            label="De dónde"
            value={kind}
            onChange={setKind}
            options={[
              { id: "recipes", label: "Recetas" },
              { id: "dishes", label: "Mis platos" },
            ]}
          />
        </div>
        {kind === "recipes" ? <Recipes {...props} /> : <Dishes {...props} />}
      </div>
    </Layer>
  );
}

function Recipes({ meal, onChanged }: Props) {
  const { data, error: loadError } = useLoad(useCallback(() => api.listMealOptions(meal.slot), [meal.slot]));
  const { busy, error, act } = useAct();
  const options = data?.filter((o) => o.recipe.id !== meal.recipe_id);
  return (
    <>
      <Problem text={error ?? loadError} />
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
              onClick={() => void act(() => api.planRecipe({ date: meal.date, slot: meal.slot, recipe_id: o.recipe.id, servings: null, start_min: null, replace_id: meal.id }), onChanged)}
            />
          </li>
        ))}
      </ul>
    </>
  );
}

function Dishes({ meal, onChanged }: Props) {
  const { data, error: loadError } = useLoad(useCallback(() => foodApi.listDishOptions(meal.slot), [meal.slot]));
  const { busy, error, act } = useAct();
  return (
    <>
      <Problem text={error ?? loadError} />
      {!data && !loadError && <p className="loading">Cargando…</p>}
      {data?.length === 0 && <p>No tienes platos tuyos que encajen aquí. Se hacen en Recetas, en «Mis platos».</p>}
      <ul className="rows" aria-label="Mis platos">
        {data?.map((o) => (
          <li key={o.dish.id}>
            <button
              type="button"
              disabled={busy}
              onClick={() => void act(() => foodApi.planDish({ date: meal.date, slot: meal.slot, dish_id: o.dish.id, servings: null, start_min: null, replace_id: meal.id }), onChanged)}
            >
              <b>{o.dish.name}</b>
              <span>
                {servingsText(o.servings)}, {kcalText(o.energy_kcal)}
              </span>
              {o.dish.favorite && <em>Preferido</em>}
            </button>
          </li>
        ))}
      </ul>
    </>
  );
}
