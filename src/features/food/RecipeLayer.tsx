// The sheet of a recipe: the dish, what goes in it and how to make it. From here it can be
// cooked now, put in the week or marked as favourite or discarded.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { MealTime } from "../../ipc/bindings/MealTime";
import type { RecipePreference } from "../../ipc/bindings/RecipePreference";
import type { RecipeView } from "../../ipc/bindings/RecipeView";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import type { CookTarget } from "./CookLayer";
import { DishStage } from "./DishStage";
import { Ingredients } from "./Ingredients";
import { kcalText, proteinText, roundText, servingsText } from "./labels";
import { PlanForm } from "./PlanForm";

export function RecipeLayer(props: {
  recipeId: string;
  today: string;
  /** Meals of a day, in order: their position is the slot. */
  meals: MealTime[];
  onClose: () => void;
  /** The mark of the recipe changed. */
  onChanged: () => void;
  onCook: (t: CookTarget) => void;
  onReview: () => void;
  /** Opens a copy as a dish of the user. */
  onAdapt: (recipeId: string) => void;
  onOpenWeek: () => void;
  onOpenCredits: () => void;
}) {
  const { recipeId } = props;
  const { data: r, error: loadError, reload } = useLoad(useCallback(() => api.getRecipe(recipeId, null), [recipeId]));
  const [error, setError] = useState<string>();
  const [planning, setPlanning] = useState(false);
  if (!r)
    return (
      <Layer label="Receta" onClose={props.onClose}>
        {loadError ? (
          <p className="banner banner-error" role="alert">
            {loadError}
          </p>
        ) : (
          <p className="loading">Cargando…</p>
        )}
      </Layer>
    );

  const mark = async (to: RecipePreference) => {
    setError(undefined);
    try {
      await api.setRecipePreference(recipeId, r.preference === to ? null : to);
      reload();
      props.onChanged();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const usable = r.suitability === "suitable";
  return (
    <Layer label={r.name} onClose={props.onClose}>
      <div className="split" data-module="food">
        <DishStage recipe={r} onOpenCredits={props.onOpenCredits} />
        <div className="split-info">
          <header>
            <h1>{r.name}</h1>
          </header>
          <ul className="pills" aria-label={`Por ${servingsText(r.servings)}`}>
            {r.minutes !== null && <li>{r.minutes} min</li>}
            <li>{kcalText(r.energy_kcal)}</li>
            <li>{proteinText(r.protein_g)}</li>
            {r.carbs_g !== null && <li>{roundText(r.carbs_g)} g de hidratos</li>}
            {r.fat_g !== null && <li>{roundText(r.fat_g)} g de grasa</li>}
          </ul>
          {!usable && <WhyNot recipe={r} onReview={props.onReview} />}
          {usable && (
            <div className="row">
              <button type="button" className="btn btn-primary btn-xl" onClick={() => props.onCook({ kind: "recipe", id: recipeId, name: r.name })}>
                Cocinar
              </button>
              {!planning && (
                <button type="button" className="btn dish-plan" onClick={() => setPlanning(true)}>
                  Ponerla en la semana
                </button>
              )}
            </div>
          )}
          {planning && (
            <PlanForm
              today={props.today}
              meals={props.meals}
              onPlan={(date, slot) => api.planRecipe({ date, slot, recipe_id: recipeId, servings: null, start_min: null, replace_id: null })}
              onOpenWeek={props.onOpenWeek}
            />
          )}
          <div className="row" role="group" aria-label="Tu opinión">
            <button type="button" className="btn btn-toggle" aria-pressed={r.preference === "favorite"} onClick={() => void mark("favorite")}>
              Preferida
            </button>
            <button type="button" className="btn btn-toggle" aria-pressed={r.preference === "dislike"} onClick={() => void mark("dislike")}>
              No me gusta
            </button>
            <button type="button" className="btn" onClick={() => props.onAdapt(recipeId)}>
              Hacer mi versión
            </button>
            {r.preference && <span className="muted">{r.preference === "favorite" ? "Saldrá más en tus propuestas." : "No te la volveremos a proponer."}</span>}
          </div>
          {error && (
            <p className="banner banner-error" role="alert">
              {error}
            </p>
          )}
          <section aria-label="Ingredientes">
            <h2>Para {servingsText(r.servings)}</h2>
            <Ingredients list={r.ingredients} />
          </section>
          {r.steps.length > 0 && (
            <section aria-label="Cómo se hace">
              <h2>Cómo se hace</h2>
              <ol className="steps">
                {r.steps.map((s, i) => (
                  <li key={i}>{s.text}</li>
                ))}
              </ol>
            </section>
          )}
        </div>
      </div>
    </Layer>
  );
}

function WhyNot(props: { recipe: RecipeView; onReview: () => void }) {
  const { reasons, suitability } = props.recipe;
  const blocked = suitability === "blocked";
  return (
    <div className="banner banner-warn" role="note">
      <p>{blocked ? "No encaja con lo que comes:" : "Antes de cocinarla, confirma estos ingredientes:"}</p>
      <ul>
        {reasons.map((x) => (
          <li key={x}>{x}</li>
        ))}
      </ul>
      {!blocked && (
        <button type="button" className="btn" onClick={props.onReview}>
          Revisar ingredientes
        </button>
      )}
    </div>
  );
}
