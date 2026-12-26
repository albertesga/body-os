// Looks for a food and picks it. What the user does not eat is shown with its reason and, unless
// it has already been eaten, cannot be picked.
import { useCallback, useId, useState } from "react";
import type { FoodHit } from "../../../ipc/bindings/food/FoodHit";
import type { FoodPage } from "../../../ipc/bindings/food/FoodPage";
import { foodApi } from "../../../ipc/foodApi";
import { useLoad } from "../../../shared/useLoad";
import { roundText } from "../labels";
import { per100, STATES } from "../toolLabels";
import { useSoon } from "../useSoon";

const NONE: FoodPage = { foods: [], has_more: false };
const SHOWN = 12;

export function hitText(f: FoodHit): string {
  const values = [f.energy_kcal !== null && `${roundText(f.energy_kcal)} kcal`, f.protein_g !== null && `${roundText(f.protein_g)} g de proteína`].filter(Boolean).join(" y ");
  return [f.brand, f.state !== "unspecified" && STATES[f.state].toLowerCase(), values ? `${values} ${per100(f.unit)}` : "sin datos de energía"].filter(Boolean).join(", ");
}

export function FoodPicker(props: { label: string; /** Something already eaten can be anything. */ any?: boolean; busy?: boolean; autoFocus?: boolean; onPick: (f: FoodHit) => void }) {
  const id = useId();
  const [text, setText] = useState("");
  const wanted = useSoon(text.trim());
  const { data, error } = useLoad(useCallback(() => (wanted ? foodApi.searchFoods({ text: wanted, filter: null, group_id: null, offset: 0 }) : Promise.resolve(NONE)), [wanted]));
  const found = wanted && text.trim() ? (data?.foods.slice(0, SHOWN) ?? []) : [];
  return (
    <div className="food-picker">
      <label htmlFor={id}>{props.label}</label>
      <input id={id} type="search" autoComplete="off" placeholder="Arroz, pollo, tomate…" autoFocus={props.autoFocus} value={text} onChange={(e) => setText(e.target.value)} />
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {wanted && data && data !== NONE && found.length === 0 && text.trim() === wanted && <p role="status">Ningún alimento con ese nombre.</p>}
      {found.length > 0 && (
        <ul className="rows" aria-label="Alimentos encontrados">
          {found.map((f) => {
            const no = !props.any && (f.blocked !== null || f.needs_review);
            return (
              <li key={f.id}>
                <button
                  type="button"
                  disabled={props.busy || no}
                  onClick={() => {
                    setText("");
                    props.onPick(f);
                  }}
                >
                  <b>{f.name}</b>
                  <span>{f.blocked ?? (f.needs_review ? "Confirma antes sus alérgenos en su ficha" : hitText(f))}</span>
                  {f.at_home && <em>En casa</em>}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
