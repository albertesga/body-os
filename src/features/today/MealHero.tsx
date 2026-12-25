// The meal that comes next, with its photo and one button: cook it.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { LoggedFood } from "../../ipc/bindings/food/LoggedFood";
import { hourText } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import type { CookTarget } from "../food/CookLayer";
import { DishPhoto } from "../food/DishPhoto";
import { dishInText, kcalText, mealWarning, proteinText } from "../food/labels";
import { MealLogLayer } from "../food/log/MealLogLayer";
import { MealOptionsLayer } from "../food/MealOptionsLayer";

export function MealHero(props: {
  meal: PlannedMeal;
  /** "Jueves 10". */
  day: string;
  today: string;
  onCook: (t: CookTarget) => void;
  /** The day has to be read again. The meal may be another one now. */
  onChanged: (m: PlannedMeal) => void;
  /** It has been logged in another way than planned, with what has to be said about it. */
  onLogged: (l: LoggedFood) => void;
}) {
  const { meal } = props;
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [changing, setChanging] = useState(false);
  const [adjusting, setAdjusting] = useState(false);
  const pending = meal.status === "planned";
  const warning = mealWarning(meal);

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
            {pending && warning && <p className="hero-warn">{warning}</p>}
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
                  <button type="button" className="btn-text" disabled={busy} onClick={() => setAdjusting(true)}>
                    No la comí tal cual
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
              {meal.status === "completed" && (
                <button type="button" className="btn-text" disabled={busy} onClick={() => setAdjusting(true)}>
                  Corregir lo apuntado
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
      {adjusting && (
        <MealLogLayer
          meal={meal}
          today={props.today}
          onClose={() => setAdjusting(false)}
          onLogged={(l) => {
            setAdjusting(false);
            props.onLogged(l);
          }}
        />
      )}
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
