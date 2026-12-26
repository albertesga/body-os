// A dish of the user: what goes in it, what it gives per serving and what to do with it. Saving
// keeps the previous version for the meals that already have it.
import { useCallback, useState } from "react";
import { api } from "../../../ipc/api";
import type { Dish } from "../../../ipc/bindings/food/Dish";
import type { MealDraft } from "../../../ipc/bindings/food/MealDraft";
import type { MealTime } from "../../../ipc/bindings/MealTime";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import type { CookTarget } from "../CookLayer";
import { PlanForm } from "../PlanForm";
import { countText } from "../toolLabels";
import { Adjust, Swap } from "./Adjust";
import { DraftLines, Sums } from "./DraftLines";
import { emptyDraft, swapped, useDraft } from "./draft";

/** Where the dish comes from: one that is saved, a recipe, a proposal or nothing. */
export type DishStart = { kind: "dish"; id: number } | { kind: "recipe"; id: string } | { kind: "draft"; name: string; draft: MealDraft } | { kind: "new" };
export type DishActions = { today: string; meals: MealTime[]; onChanged: () => void; onCook: (t: CookTarget) => void; onOpenWeek: () => void };

async function open(start: DishStart): Promise<Dish> {
  if (start.kind === "dish") return foodApi.getDish(start.id, null);
  if (start.kind === "recipe") return foodApi.getDish(null, start.id);
  const draft = start.kind === "draft" ? start.draft : emptyDraft();
  return {
    id: null,
    name: start.kind === "draft" ? start.name : "",
    draft,
    steps: "",
    notes: "",
    tags: [],
    favorite: false,
    archived: false,
    recipe_id: null,
    adapted_from: null,
    evaluation: await foodApi.evaluateDish(draft),
  };
}

export function DishLayer(props: DishActions & { start: DishStart; onClose: () => void }) {
  const [start, setStart] = useState(props.start);
  const { data, error } = useLoad(useCallback(() => open(start), [start]));
  /** The dish once saved here, without closing it. */
  const [saved, setSaved] = useState<Dish>();
  const dish = saved ?? data;
  const label = dish ? dish.name || "Nuevo plato" : "Plato";
  return (
    <Layer label={label} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <Problem text={error} />
        {!dish && !error && <p className="loading">Cargando…</p>}
        {dish && (
          <Editor
            key={dish.id ?? "new"}
            {...props}
            dish={dish}
            onSaved={(d) => {
              setSaved(d);
              props.onChanged();
            }}
            onOther={(id) => {
              setSaved(undefined);
              setStart({ kind: "dish", id });
              props.onChanged();
            }}
          />
        )}
      </div>
    </Layer>
  );
}

function Editor(props: DishActions & { dish: Dish; onSaved: (d: Dish) => void; onOther: (id: number) => void; onClose: () => void }) {
  const { dish } = props;
  const [name, setName] = useState(dish.name);
  const [steps, setSteps] = useState(dish.steps);
  const [notes, setNotes] = useState(dish.notes);
  const [tags, setTags] = useState(dish.tags.join(", "));
  const { draft, setDraft, evaluation, error: evalError } = useDraft(dish.draft, dish.evaluation);
  const [swap, setSwap] = useState<number>();
  const [planning, setPlanning] = useState(false);
  const [outdated, setOutdated] = useState(0);
  const [note, setNote] = useState<string>();
  const { busy, error, act, setError } = useAct();
  const id = dish.id;
  const changed = id === null || draft !== dish.draft || name !== dish.name || steps !== dish.steps || notes !== dish.notes || tags !== dish.tags.join(", ");

  const save = () => {
    if (!name.trim()) return setError("Ponle un nombre al plato.");
    if (draft.ingredients.length === 0) return setError("Añade al menos un ingrediente.");
    setNote(undefined);
    const list = [...new Set(tags.split(",").map((t) => t.trim()))].filter(Boolean);
    void act(
      () => foodApi.saveDish({ id, name: name.trim(), draft, steps, notes, tags: list, recipe_id: id === null ? dish.recipe_id : null }, props.today),
      (r) => {
        setName(r.dish.name);
        setTags(r.dish.tags.join(", "));
        setDraft(r.dish.draft);
        setOutdated(r.outdated_meals);
        setNote("Plato guardado.");
        props.onSaved(r.dish);
      },
    );
  };
  const mark = (favorite: boolean | null, archived: boolean | null) =>
    void act(
      () => foodApi.markDish(id!, favorite, archived),
      () => props.onSaved({ ...dish, favorite: favorite ?? dish.favorite, archived: archived ?? dish.archived }),
    );

  return (
    <>
      <h1>{id === null ? "Nuevo plato" : dish.name}</h1>
      {dish.adapted_from && <p className="lead">Tu versión de «{dish.adapted_from}». La receta sigue igual.</p>}
      {dish.archived && <p className="banner banner-warn">Está archivado: no se ofrece para planificar.</p>}
      {id !== null && (
        <div className="row">
          {!dish.archived && (
            <>
              <button type="button" className="btn btn-primary" onClick={() => props.onCook({ kind: "dish", id, name: dish.name })}>
                Cocinar
              </button>
              {!planning && (
                <button type="button" className="btn" onClick={() => setPlanning(true)}>
                  Ponerlo en la semana
                </button>
              )}
            </>
          )}
          <button type="button" className="btn btn-toggle" aria-pressed={dish.favorite} disabled={busy} onClick={() => mark(!dish.favorite, null)}>
            Preferido
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => void act(() => foodApi.duplicateDish(id), (d) => d.id !== null && props.onOther(d.id))}>
            Duplicar
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => mark(null, !dish.archived)}>
            {dish.archived ? "Recuperar" : "Archivar"}
          </button>
        </div>
      )}
      {planning && id !== null && (
        <PlanForm today={props.today} meals={props.meals} onOpenWeek={props.onOpenWeek} onPlan={(date, slot) => foodApi.planDish({ date, slot, dish_id: id, servings: null, start_min: null, replace_id: null })} />
      )}
      <div className="mini-form">
        <div className="pair">
          <label>
            Nombre
            <input value={name} maxLength={120} onChange={(e) => setName(e.target.value)} />
          </label>
          <AmountField label="Raciones que salen" value={draft.servings} onChange={(n) => n !== null && n > 0 && setDraft({ ...draft, servings: n })} />
        </div>
      </div>
      {swap === undefined ? (
        <DraftLines
          ingredients={draft.ingredients}
          evaluation={evaluation}
          onChange={(ingredients) => setDraft({ ...draft, ingredients })}
          extra={(at, line) => (
            <>
              <label className="wk-check">
                <input
                  type="checkbox"
                  aria-label={`No cambiar ${line.name} al ajustar`}
                  checked={draft.ingredients[at]!.locked}
                  onChange={(e) => setDraft({ ...draft, ingredients: swapped(draft.ingredients, at, { ...draft.ingredients[at]!, locked: e.target.checked }) })}
                />
                Candado
              </label>
              <button type="button" className="btn-text" aria-label={`Cambiar ${line.name} por otro`} onClick={() => setSwap(at)}>
                Cambiar
              </button>
            </>
          )}
        />
      ) : (
        <Swap
          draft={draft}
          at={swap}
          name={evaluation?.lines[swap]?.name.toLowerCase() ?? "este ingrediente"}
          onAccept={(d) => {
            setDraft(d);
            setSwap(undefined);
          }}
          onClose={() => setSwap(undefined)}
        />
      )}
      <Problem text={evalError} />
      <Sums evaluation={evaluation} label="Por ración" />
      {draft.ingredients.length > 0 && swap === undefined && <Adjust draft={draft} meals={props.meals} onAccept={setDraft} />}
      <Fold summary="Preparación, notas y etiquetas" openWhen={dish.steps || dish.notes || undefined}>
        <div className="mini-form">
          <label>
            Preparación, un paso por línea
            <textarea rows={5} maxLength={20000} value={steps} onChange={(e) => setSteps(e.target.value)} />
          </label>
          <label>
            Notas
            <textarea rows={3} maxLength={2000} value={notes} onChange={(e) => setNotes(e.target.value)} />
          </label>
          <label>
            Etiquetas, separadas por comas
            <input value={tags} placeholder="cena, para llevar" onChange={(e) => setTags(e.target.value)} />
          </label>
        </div>
      </Fold>
      <footer className="reviews-foot">
        <Problem text={error} />
        {note && !changed && (
          <div className="banner banner-ok" role="status">
            {note}{" "}
            {outdated > 0 && (
              <>
                {countText(outdated, "comida pendiente tiene", "comidas pendientes tienen")} la versión de antes.{" "}
                <button
                  type="button"
                  className="link-text"
                  disabled={busy}
                  onClick={() =>
                    void act(
                      () => foodApi.updateDishMeals(id!, props.today),
                      (n) => {
                        setOutdated(0);
                        setNote(`${countText(n, "comida actualizada", "comidas actualizadas")}.`);
                      },
                    )
                  }
                >
                  Actualizarlas
                </button>
              </>
            )}
          </div>
        )}
        <button type="button" className="btn btn-primary btn-xl" disabled={busy || !changed} onClick={save}>
          Guardar plato
        </button>
      </footer>
    </>
  );
}

/** The meals of a day, to open a dish from any screen. */
export const loadMeals = async (): Promise<MealTime[]> => (await api.getFoodState()).settings?.meals ?? [];
