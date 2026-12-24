// The meal that comes next, with its photo and one button: cook it.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import { hourText } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import type { CookTarget } from "../food/CookLayer";
import { DishPhoto } from "../food/DishPhoto";
import { dishInText, kcalText, proteinText } from "../food/labels";
import { MealOptionsLayer } from "../food/MealOptionsLayer";

export function MealHero(props: {
  meal: PlannedMeal;
  /** "Jueves 10". */
  day: string;
  onCook: (t: CookTarget) => void;
  /** The day has to be read again. The meal may be another one now. */
  onChanged: (m: PlannedMeal) => void;
}) {
  const { meal } = props;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [changing, setChanging] = useState(false);
  const pending = meal.status === "planned";

  const run = async (op: () => Promise<PlannedMeal>) => {
    setBusy(true);
    setError(undefined);
    try {
      props.onChanged(await op());
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  return (
    <>
      <section className="hero hero-food" data-module="food" data-photo={meal.photo ? "" : undefined} aria-label={`${meal.slot_name} de hoy`}>
        <div className="hero-text">
          <p>{props.day}</p>
          <div>
            <h1 tabIndex={-1}>
              {pending ? `A las ${hourText(meal.start_min)}, ${dishInText(meal.name)}` : `${meal.status === "completed" ? "Ya apuntada" : "Saltada"}: ${dishInText(meal.name)}`}
            </h1>
            <p className="lead">
              {meal.slot_name}, {kcalText(meal.energy_kcal)}, {proteinText(meal.protein_g)}
            </p>
            {pending && meal.blocked_foods.length > 0 && <p className="hero-warn">Lleva {meal.blocked_foods.join(", ")}, que ya no comes. Cámbiala por otra.</p>}
          </div>
          <div>
            <div className="row">
              {pending ? (
                <>
                  <button type="button" className="btn btn-on btn-xl" onClick={() => props.onCook({ kind: "meal", id: meal.id, name: meal.name, eaten: false })}>
                    Cocinar
                  </button>
                  <button type="button" className="btn btn-outline" disabled={busy} onClick={(e) => isFirstClick(e) && void run(() => api.logMeal(meal.id))}>
                    Ya me la he comido
                  </button>
                  <button type="button" className="btn-text" disabled={busy} onClick={() => setChanging(true)}>
                    Cambiarla
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="btn btn-outline"
                  disabled={busy}
                  onClick={(e) => isFirstClick(e) && void run(() => (meal.status === "completed" ? api.undoMealLog(meal.id) : api.updateMeal(meal.id, { skipped: false })))}
                >
                  {meal.status === "completed" ? "Deshacer" : "Volver a dejarla pendiente"}
                </button>
              )}
            </div>
            {error && (
              <p className="banner banner-error" role="alert">
                {error}
              </p>
            )}
          </div>
        </div>
        {meal.photo && (
          <div className="hero-art">
            <DishPhoto file={meal.photo} name={meal.name} eager />
          </div>
        )}
      </section>
      {changing && (
        <MealOptionsLayer
          meal={meal}
          onClose={() => setChanging(false)}
          onChanged={(m) => {
            setChanging(false);
            props.onChanged(m);
          }}
        />
      )}
    </>
  );
}
