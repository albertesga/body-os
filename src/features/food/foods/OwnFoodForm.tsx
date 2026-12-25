// A food written from its label, or the correction of one. The figures that do not add up are
// pointed out before saving; it is the label that decides.
import { useCallback, useState } from "react";
import type { FoodSheet } from "../../../ipc/bindings/food/FoodSheet";
import type { FoodUnit } from "../../../ipc/bindings/food/FoodUnit";
import type { OwnFoodInput } from "../../../ipc/bindings/food/OwnFoodInput";
import type { PreparationState } from "../../../ipc/bindings/food/PreparationState";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { STATES } from "../toolLabels";
import { useSoon } from "../useSoon";

const CARBS = ["carbohydrate_label", "carbohydrate_available", "carbohydrate_total"];
/** In the order of a label of the EU. */
const fields = (carbs: string) => [
  { code: "energy_kcal", label: "Energía", unit: "kcal" },
  { code: "fat_total", label: "Grasas", unit: "g" },
  { code: "fat_saturated", label: "Saturadas", unit: "g" },
  { code: carbs, label: "Hidratos de carbono", unit: "g" },
  { code: "sugars", label: "Azúcares", unit: "g" },
  { code: "fiber", label: "Fibra", unit: "g" },
  { code: "protein", label: "Proteínas", unit: "g" },
];

type Values = Record<string, number | null>;

/** What the food already has: the parts that are not on this form are kept too. */
function valuesOf(s: FoodSheet | undefined): Values {
  const out: Values = {};
  for (const n of s?.nutrients ?? []) if (n.value !== null && !n.calculated) out[n.code] = n.value;
  return out;
}

export function OwnFoodForm(props: { corrects?: FoodSheet; onSaved: (f: FoodSheet) => void; onClose: () => void }) {
  const { corrects } = props;
  const stored = valuesOf(corrects);
  const carbs = CARBS.find((c) => stored[c] !== undefined) ?? CARBS[0]!;
  const [name, setName] = useState(corrects?.food.name ?? "");
  const [brand, setBrand] = useState(corrects?.food.brand ?? "");
  const [state, setState] = useState<PreparationState>(corrects?.food.state ?? "as_sold");
  const [unit, setUnit] = useState<FoodUnit>(corrects?.food.unit ?? "g");
  const [serving, setServing] = useState<number | null>(null);
  const [perServing, setPerServing] = useState(false);
  const [values, setValues] = useState<Values>(stored);
  /** Labels say salt; some laboratories, sodium. */
  const [salt, setSalt] = useState<"salt" | "sodium">(stored.sodium !== undefined ? "sodium" : "salt");
  const [note, setNote] = useState(corrects?.note ?? "");
  const { busy, error, act, setError } = useAct();
  const input: OwnFoodInput = {
    name: name.trim(),
    brand: brand.trim() || null,
    state,
    unit,
    serving_size: perServing ? serving : null,
    nutrients: Object.entries(values).map(([code, value]) => ({ code, value })),
    note: note.trim() || null,
  };
  // As text, so the same figures are the same value.
  const asked = useSoon(JSON.stringify({ ...input, name: input.name || "Alimento" }));
  const check = useLoad(useCallback(() => foodApi.checkLabel(JSON.parse(asked) as OwnFoodInput), [asked]));
  const set = (code: string, v: number | null) => setValues((all) => ({ ...all, [code]: v }));
  const save = () => {
    if (!input.name) return setError("Escribe el nombre del alimento.");
    if (perServing && !serving) return setError("Escribe cuánto pesa la ración.");
    void act(() => foodApi.saveOwnFood(input, corrects?.food.id ?? null), props.onSaved);
  };
  return (
    <Layer label={corrects ? `Corregir ${corrects.food.name}` : "Nuevo alimento"} onClose={props.onClose}>
      <form
        className="layer-form mini-form"
        noValidate
        data-module="food"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <h1>{corrects ? "Corregir un alimento" : "Nuevo alimento"}</h1>
        {corrects && <p>Se guarda como tuyo y se usa desde ahora en tus platos y registros. El original, lo que ya has comido y las recetas de la app no cambian.</p>}
        <div className="pair">
          <label>
            Nombre
            <input data-autofocus="" value={name} maxLength={120} onChange={(e) => setName(e.target.value)} />
          </label>
          <label>
            Marca, si la tiene
            <input value={brand} maxLength={120} onChange={(e) => setBrand(e.target.value)} />
          </label>
        </div>
        <div className="pair">
          <label>
            Cómo está
            <select value={state} onChange={(e) => setState(e.target.value as PreparationState)}>
              {(Object.keys(STATES) as PreparationState[]).map((s) => (
                <option key={s} value={s}>
                  {STATES[s]}
                </option>
              ))}
            </select>
          </label>
          <label>
            Se mide en
            <select value={unit} disabled={!!corrects} onChange={(e) => setUnit(e.target.value as FoodUnit)}>
              <option value="g">Gramos</option>
              <option value="ml">Mililitros</option>
            </select>
          </label>
        </div>
        <h2>Lo que dice la etiqueta</h2>
        <Picks
          label="Los datos son"
          value={perServing ? "serving" : "100"}
          onChange={(x) => setPerServing(x === "serving")}
          options={[
            { id: "100", label: `Por 100 ${unit}` },
            { id: "serving", label: "Por ración" },
          ]}
        />
        {perServing && <AmountField label="Una ración son" unit={unit} value={serving} onChange={setServing} />}
        <p className="muted">Deja vacío lo que no ponga: se guarda como «sin dato», no como cero.</p>
        <div className="label-grid">
          {fields(carbs).map((f) => (
            <AmountField key={f.code} label={f.label} unit={f.unit} value={values[f.code] ?? null} onChange={(n) => set(f.code, n)} />
          ))}
          <AmountField label={salt === "salt" ? "Sal" : "Sodio"} unit={salt === "salt" ? "g" : "mg"} value={values[salt] ?? null} onChange={(n) => set(salt, n)} />
          <label>
            En la etiqueta pone
            <select
              value={salt}
              onChange={(e) => {
                const next = e.target.value as "salt" | "sodium";
                // Only one of the two is kept: the other is worked out from it.
                setValues((all) => Object.fromEntries(Object.entries(all).filter(([code]) => code !== salt)));
                setSalt(next);
              }}
            >
              <option value="salt">Sal</option>
              <option value="sodium">Sodio</option>
            </select>
          </label>
        </div>
        {check.data?.warnings.map((w) => (
          <p key={w} className="banner banner-warn" role="status">
            {w} Puedes guardarlo igual.
          </p>
        ))}
        <label>
          Nota
          <input value={note} maxLength={500} placeholder="De dónde sale el dato" onChange={(e) => setNote(e.target.value)} />
        </label>
        <footer className="save-bar">
          <Problem text={error} />
          <button type="submit" className="btn btn-primary btn-xl" disabled={busy}>
            Guardar alimento
          </button>
          <button type="button" className="btn-text" onClick={props.onClose}>
            Cancelar
          </button>
        </footer>
      </form>
    </Layer>
  );
}
