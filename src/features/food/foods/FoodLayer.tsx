// Everything about one food in one place: what it has and who says so, whether the user likes
// it, how much there is at home, its price and its allergens.
import { useCallback, useState } from "react";
import type { Allergen } from "../../../ipc/bindings/Allergen";
import type { FoodOrigin } from "../../../ipc/bindings/FoodOrigin";
import type { FoodNutrient } from "../../../ipc/bindings/food/FoodNutrient";
import type { FoodSheet } from "../../../ipc/bindings/food/FoodSheet";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Chip } from "../../onboarding/steps";
import { AmountField } from "../AmountField";
import { ALLERGENS, ORIGINS } from "../labels";
import { fineText, FROM, LEVELS, listText, per100, STATES, TASTES } from "../toolLabels";
import { OwnFoodForm } from "./OwnFoodForm";
import { portionLabelEs } from "./portionLabel";
import { PriceForm } from "./PriceForm";

const MAIN = ["energy_kcal", "protein", "carbohydrate_label", "carbohydrate_available", "carbohydrate_total", "sugars", "fat_total", "fat_saturated", "fiber", "salt"];

const nutrientText = (n: FoodNutrient) => (n.trace ? "trazas" : n.value === null ? "sin dato" : `${fineText(n.value)} ${n.unit}${n.calculated ? " (calculado)" : ""}`);

export function FoodLayer(props: { foodId: string; today: string; onClose: () => void; onChanged: () => void }) {
  const [id, setId] = useState(props.foodId);
  const { data, error } = useLoad(useCallback(() => foodApi.getFood(id), [id]));
  const [fresh, setFresh] = useState<FoodSheet>();
  const [correcting, setCorrecting] = useState(false);
  const sheet = fresh?.food.id === id ? fresh : data?.food.id === id ? data : undefined;
  const changed = (s: FoodSheet) => {
    setFresh(s);
    setId(s.food.id);
    props.onChanged();
  };
  return (
    <Layer label={sheet?.food.name ?? "Alimento"} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <Problem text={error} />
        {!sheet && !error && <p className="loading">Cargando…</p>}
        {sheet && <Sheet key={sheet.food.id} sheet={sheet} today={props.today} onChanged={changed} onOpen={setId} onCorrect={() => setCorrecting(true)} />}
      </div>
      {correcting && sheet && (
        <OwnFoodForm
          corrects={sheet}
          onClose={() => setCorrecting(false)}
          onSaved={(s) => {
            setCorrecting(false);
            changed(s);
          }}
        />
      )}
    </Layer>
  );
}

function Sheet(props: { sheet: FoodSheet; today: string; onChanged: (s: FoodSheet) => void; onOpen: (id: string) => void; onCorrect: () => void }) {
  const { sheet: s } = props;
  const { food: f } = s;
  const { busy, error, act } = useAct();
  const main = s.nutrients.filter((n) => MAIN.includes(n.code));
  const rest = s.nutrients.filter((n) => !MAIN.includes(n.code));
  const run = (op: () => Promise<FoodSheet>) => void act(op, props.onChanged);
  return (
    <>
      <h1>{f.name}</h1>
      <ul className="pills" aria-label="Qué es">
        {[f.brand, f.state !== "unspecified" && STATES[f.state], s.group, FROM[f.source]].filter(Boolean).map((x) => (
          <li key={String(x)}>{x}</li>
        ))}
      </ul>
      {f.blocked && <p className="banner banner-warn">{f.blocked}. No se usa en tus platos ni en tus propuestas.</p>}
      {s.corrects && (
        <p>
          Corrige a{" "}
          <button type="button" className="link-text" onClick={() => props.onOpen(s.corrects!.id)}>
            {s.corrects.name}
          </button>
          .
        </p>
      )}
      {s.corrected_by && (
        <p>
          Tienes una versión corregida:{" "}
          <button type="button" className="link-text" onClick={() => props.onOpen(s.corrected_by!.id)}>
            {s.corrected_by.name}
          </button>
          .
        </p>
      )}
      <section aria-label="Lo que tiene">
        <h2>Lo que tiene {per100(f.unit)}</h2>
        <NutrientTable list={main} />
        {rest.length > 0 && (
          <Fold summary={`Vitaminas, minerales y otros (${rest.length})`}>
            <NutrientTable list={rest} />
          </Fold>
        )}
        <p className="muted small">
          Fuente: {s.source_name}. {s.license}.{s.note && ` ${s.note}`}
        </p>
      </section>
      {s.portions.length > 0 && (
        <Fold summary="Medidas de casa">
          <ul>
            {s.portions.map((p, i) => (
              <li key={i}>
                {portionLabelEs(p.label)}: {fineText(p.gramWeight)} g
              </li>
            ))}
          </ul>
        </Fold>
      )}
      <Problem text={error} />
      <section aria-label="¿Te gusta?">
        <h2>¿Te gusta?</h2>
        {f.level === "exclude" ? (
          <p>No lo comes. Se cambia en Ajustes, en Comida.</p>
        ) : (
          <Picks label="Tu opinión" value={f.level} onChange={(level) => !busy && run(() => foodApi.setOpinion(f.id, { level, prep_minutes: s.prep_minutes }))} options={TASTES.map((id) => ({ id, label: LEVELS[id] }))} />
        )}
      </section>
      <AtHome sheet={s} busy={busy} onSave={(amount) => run(async () => (await foodApi.setPantry(f.id, amount, s.home_note), foodApi.getFood(f.id)))} onRemove={() => run(async () => (await foodApi.removePantry(f.id, true), foodApi.getFood(f.id)))} />
      <section aria-label="Precio">
        <h2>Precio</h2>
        <PriceForm foodId={f.id} unit={f.unit} current={s.price} today={props.today} onSaved={() => run(() => foodApi.getFood(f.id))} />
      </section>
      <Minutes sheet={s} busy={busy} onSave={(prep_minutes) => run(() => foodApi.setOpinion(f.id, { level: null, prep_minutes }))} />
      <Allergens sheet={s} busy={busy} onSave={(origin, allergens) => run(() => foodApi.confirmAllergens(f.id, origin, allergens))} />
      <div className="row">
        <button type="button" className="btn" onClick={props.onCorrect}>
          Corregir sus datos
        </button>
        <button type="button" className="btn" disabled={busy} onClick={() => run(() => foodApi.duplicateFood(f.id))}>
          Duplicar
        </button>
      </div>
    </>
  );
}

function NutrientTable({ list }: { list: FoodNutrient[] }) {
  return (
    <table className="bars-table">
      <tbody>
        {list.map((n) => (
          <tr key={n.code}>
            <th scope="row">{n.name}</th>
            <td>{nutrientText(n)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function AtHome(props: { sheet: FoodSheet; busy: boolean; onSave: (amount: number | null) => void; onRemove: () => void }) {
  const { food: f, home_amount, home_note } = props.sheet;
  const [amount, setAmount] = useState(home_amount);
  return (
    <section aria-label="En casa">
      <h2>En casa</h2>
      <p>
        {f.at_home ? (home_amount === null ? "Lo tienes, sin cantidad." : `Tienes ${fineText(home_amount)} ${f.unit}.`) : "No está en tu lista de lo que hay en casa."}
        {home_note && ` ${home_note}.`}
      </p>
      <div className="dish-form">
        <AmountField label="Cuánto hay" unit={f.unit} hint="Vacío si no lo sabes" value={amount} onChange={setAmount} />
        <button type="button" className="btn" disabled={props.busy || (f.at_home && amount === home_amount)} onClick={() => props.onSave(amount)}>
          {f.at_home ? "Cambiar" : "Lo tengo"}
        </button>
        {f.at_home && (
          <button type="button" className="btn-text" disabled={props.busy} onClick={props.onRemove}>
            Se ha gastado
          </button>
        )}
      </div>
    </section>
  );
}

function Minutes(props: { sheet: FoodSheet; busy: boolean; onSave: (n: number | null) => void }) {
  const { prep_minutes } = props.sheet;
  const [n, setN] = useState<number | null>(prep_minutes);
  return (
    <section aria-label="Tiempo de preparación">
      <h2>Tiempo de preparación</h2>
      <div className="dish-form">
        <AmountField label="Minutos que te lleva" hint="Se suman en tus platos y al cocinar para varios días" value={n} onChange={(x) => setN(x === null ? null : Math.round(x))} />
        <button type="button" className="btn" disabled={props.busy || n === prep_minutes} onClick={() => props.onSave(n)}>
          Guardar
        </button>
      </div>
    </section>
  );
}

function Allergens(props: { sheet: FoodSheet; busy: boolean; onSave: (origin: FoodOrigin, allergens: Allergen[]) => void }) {
  const { sheet: s } = props;
  const [origin, setOrigin] = useState<FoodOrigin | null>(s.origin);
  const [on, setOn] = useState<Allergen[]>(s.allergens);
  return (
    <section aria-label="Alérgenos">
      <h2>Alérgenos</h2>
      <p>
        {s.allergens_known
          ? s.allergens.length > 0
            ? `Lleva ${listText(s.allergens.map((a) => ALLERGENS[a].toLowerCase()))}.`
            : "Sin alérgenos declarados."
          : "Nadie los ha comprobado todavía. Con alergias o una forma de comer, no se usa hasta que lo hagas."}
      </p>
      <Fold summary={s.allergens_known ? "Corregirlos" : "Comprobarlos"} openWhen={s.food.needs_review || undefined}>
        <div className="mini-form">
          <p>Mira el envase: manda siempre, también por trazas.</p>
          <label>
            Origen
            <select value={origin ?? ""} onChange={(e) => setOrigin((e.target.value || null) as FoodOrigin | null)}>
              <option value="">Elige…</option>
              {Object.entries(ORIGINS).map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <div className="chips" role="group" aria-label="Lleva">
            {(Object.keys(ALLERGENS) as Allergen[]).map((x) => (
              <Chip key={x} pressed={on.includes(x)} onClick={() => setOn(on.includes(x) ? on.filter((y) => y !== x) : [...on, x])}>
                {ALLERGENS[x]}
              </Chip>
            ))}
          </div>
          <button type="button" className="btn" disabled={props.busy || origin === null} onClick={() => origin && props.onSave(origin, on)}>
            Lo he comprobado
          </button>
        </div>
      </Fold>
    </section>
  );
}

