// Everything about one planned meal. The recipe, the amounts and the record belong to the
// food module; here only the day and the hour wait for the button.
import { useState } from "react";
import type { AppError } from "../../ipc/bindings/AppError";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import { hourText, parseHour } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { DishPhoto } from "../food/DishPhoto";
import { kcalText, mealWarning, proteinText, servingsText } from "../food/labels";
import { Field, invalidProps } from "./Field";
import type { Slot } from "./IslandPanel";
import { DAY_END } from "./layout";

const HALF = 0.5;
/** The limit of Rust. */
const MAX_SERVINGS = 20;

export function MealPanel(props: {
  meal: PlannedMeal;
  busy: boolean;
  /** Error of the last change asked for here. */
  error?: string;
  onSlot: (s: Slot) => void;
  onMove: (s: Slot) => void;
  onServings: (n: number) => void;
  onCook: () => void;
  onChange: () => void;
  onEat: (eaten: boolean) => void;
  /** Not eaten as planned, or logged wrong. */
  onAdjust: () => void;
  onRepeat: () => void;
  onSkip: (skipped: boolean) => void;
  onRemove: () => void;
  onClose: () => void;
}) {
  const { meal } = props;
  const [date, setDate] = useState(meal.date);
  const [hour, setHour] = useState(hourText(meal.start_min));
  const [error, setError] = useState<AppError>();
  const start = parseHour(hour);
  const pending = meal.status === "planned";
  const warning = mealWarning(meal);
  const moved = date !== meal.date || hour !== hourText(meal.start_min);

  const draw = (d: string, at: number | null) => {
    if (d && at !== null) props.onSlot({ date: d, start_min: Math.min(at, DAY_END - meal.duration_min), duration_min: meal.duration_min });
  };
  return (
    <section className="wk-panel" aria-label="Comida" data-module="food">
      <header>
        <h2 tabIndex={-1}>{meal.name}</h2>
        <button type="button" className="btn btn-ghost" onClick={props.onClose}>
          Cerrar
        </button>
      </header>
      <div className="wk-dish">
        <DishPhoto file={meal.photo} name={meal.name} eager />
      </div>
      <p>
        {meal.slot_name}, {kcalText(meal.energy_kcal)}, {proteinText(meal.protein_g)}
      </p>
      {pending && warning && (
        <p className="banner banner-warn" role="note">
          {warning}
        </p>
      )}
      {props.error && (
        <p className="banner banner-error" role="alert">
          {props.error}
        </p>
      )}
      <button type="button" className="btn btn-primary wk-start" onClick={props.onCook}>
        {pending ? "Cocinar" : "Ver la receta"}
      </button>
      {pending && (
        <>
          <div className="wk-actions">
            <button type="button" className="btn" disabled={props.busy} onClick={props.onChange}>
              Cambiar
            </button>
            <button type="button" className="btn" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onEat(true)}>
              Ya me la he comido
            </button>
          </div>
          <div className="wk-servings" role="group" aria-label="Raciones">
            <button type="button" className="btn" aria-label="Media ración menos" disabled={props.busy || meal.servings <= HALF} onClick={() => props.onServings(Math.max(HALF, meal.servings - HALF))}>
              −
            </button>
            <strong aria-live="polite">{servingsText(meal.servings)}</strong>
            <button type="button" className="btn" aria-label="Media ración más" disabled={props.busy || meal.servings >= MAX_SERVINGS} onClick={() => props.onServings(Math.min(MAX_SERVINGS, meal.servings + HALF))}>
              +
            </button>
          </div>
          <form
            className="wk-panel"
            aria-label="Día y hora"
            noValidate
            onSubmit={(e) => {
              e.preventDefault();
              const fail = (field: string, message: string) => setError({ kind: "validation", field, message });
              if (!date) return fail("date", "Elige un día.");
              if (start === null) return fail("start_min", "Escribe la hora.");
              setError(undefined);
              props.onMove({ date, start_min: start, duration_min: meal.duration_min });
            }}
          >
            <Field label="Día" field="date" error={error}>
              <input
                type="date"
                value={date}
                onChange={(e) => {
                  setDate(e.target.value);
                  draw(e.target.value, start);
                }}
                {...invalidProps(error, "date")}
              />
            </Field>
            <Field label="Hora" field="start_min" error={error}>
              <input
                type="time"
                value={hour}
                onChange={(e) => {
                  setHour(e.target.value);
                  draw(date, parseHour(e.target.value));
                }}
                {...invalidProps(error, "start_min")}
              />
            </Field>
            {moved && (
              <button type="submit" className="btn btn-primary" disabled={props.busy}>
                Guardar la hora
              </button>
            )}
          </form>
          <div className="row">
            <button type="button" className="btn-text" disabled={props.busy} onClick={props.onAdjust}>
              No la comí tal cual
            </button>
            <button type="button" className="btn-text" disabled={props.busy} onClick={props.onRepeat}>
              Repetirla otros días
            </button>
            <button type="button" className="btn-text" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onSkip(true)}>
              Hoy me la salto
            </button>
            <button type="button" className="btn-text" disabled={props.busy} onClick={(e) => isFirstClick(e) && props.onRemove()}>
              Quitar
            </button>
          </div>
        </>
      )}
      {!pending && (
        <>
          <p className="wk-hint">{meal.status === "completed" ? `Comida: ${servingsText(meal.servings)}. Lo apuntado no cambia aunque cambie la receta.` : "Te la has saltado: no cuenta en el día."}</p>
          <button type="button" className="btn" disabled={props.busy} onClick={(e) => isFirstClick(e) && (meal.status === "completed" ? props.onEat(false) : props.onSkip(false))}>
            {meal.status === "completed" ? "Deshacer" : "Volver a dejarla pendiente"}
          </button>
          <div className="row">
            {meal.status === "completed" && (
              <button type="button" className="btn-text" disabled={props.busy} onClick={props.onAdjust}>
                Corregir lo apuntado
              </button>
            )}
            <button type="button" className="btn-text" disabled={props.busy} onClick={props.onRepeat}>
              Repetirla otros días
            </button>
          </div>
        </>
      )}
    </section>
  );
}
