// The sheet of a recipe: the dish, what goes in it and how to make it. From here it can be
// cooked now, put in the week or marked as favourite or discarded.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { MealTime } from "../../ipc/bindings/MealTime";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { RecipePreference } from "../../ipc/bindings/RecipePreference";
import type { RecipeView } from "../../ipc/bindings/RecipeView";
import { addDays, dayLabel } from "../../shared/dates";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import type { CookTarget } from "./CookLayer";
import { DishStage } from "./DishStage";
import { Ingredients } from "./Ingredients";
import { kcalText, proteinText, roundText, servingsText } from "./labels";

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
          <div className="row">
            <button type="button" className="btn btn-primary btn-xl" onClick={() => props.onCook({ kind: "recipe", id: recipeId, name: r.name })}>
              Cocinar
            </button>
            {usable && !planning && (
              <button type="button" className="btn dish-plan" onClick={() => setPlanning(true)}>
                Ponerla en la semana
              </button>
            )}
          </div>
          {planning && <PlanForm recipeId={recipeId} today={props.today} meals={props.meals} onOpenWeek={props.onOpenWeek} />}
          <div className="row" role="group" aria-label="Tu opinión">
            <button type="button" className="btn btn-toggle" aria-pressed={r.preference === "favorite"} onClick={() => void mark("favorite")}>
              Preferida
            </button>
            <button type="button" className="btn btn-toggle" aria-pressed={r.preference === "dislike"} onClick={() => void mark("dislike")}>
              No me gusta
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
      <p>{blocked ? "No encaja con lo que comes, así que no se puede poner en la semana:" : "Antes de ponerla en la semana, confirma estos ingredientes:"}</p>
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

/** Day and meal for a recipe. The servings are the closest to the target of that meal. */
function PlanForm(props: { recipeId: string; today: string; meals: MealTime[]; onOpenWeek: () => void }) {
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
        api.planRecipe({ date, slot, recipe_id: props.recipeId, servings: null, start_min: null, replace_id: null }).then(setDone, (err) => {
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
