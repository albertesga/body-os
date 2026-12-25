// Alimentos: the foods the app comes with and the ones of the user, by name and without network.
import { useCallback, useEffect, useState } from "react";
import type { FoodFilter } from "../../../ipc/bindings/food/FoodFilter";
import type { FoodHit } from "../../../ipc/bindings/food/FoodHit";
import type { FoodPage } from "../../../ipc/bindings/food/FoodPage";
import { errorMessage } from "../../../ipc/api";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem } from "../../../shared/bits";
import { useLoad } from "../../../shared/useLoad";
import { useLatest } from "../../../shared/useLatest";
import { useSoon } from "../useSoon";
import { FoodLayer } from "./FoodLayer";
import { hitText } from "./FoodPicker";
import { OwnFoodForm } from "./OwnFoodForm";

const FILTERS: { id: FoodFilter | "all"; label: string }[] = [
  { id: "all", label: "Todos" },
  { id: "own", label: "Míos" },
  { id: "at_home", label: "En casa" },
  { id: "favorites", label: "Me gustan" },
];

export function FoodsTab(props: { today: string; creating: boolean; onCreating: (on: boolean) => void }) {
  const [text, setText] = useState("");
  const [filter, setFilter] = useState<FoodFilter | "all">("all");
  const [group, setGroup] = useState("");
  const [open, setOpen] = useState<string>();
  const wanted = useSoon(text.trim());
  const groups = useLoad(foodApi.listFoodGroups);
  const ask = useCallback((offset: number) => foodApi.searchFoods({ text: wanted, filter: filter === "all" ? null : filter, group_id: group || null, offset }), [wanted, filter, group]);
  const [page, setPage] = useState<FoodPage>();
  const [error, setError] = useState<string>();
  const [version, setVersion] = useState(0);
  const latest = useLatest();
  useEffect(() => {
    const isWanted = latest();
    ask(0).then(
      (p) => isWanted() && (setPage(p), setError(undefined)),
      (e) => isWanted() && setError(errorMessage(e)),
    );
  }, [latest, ask, version]);
  const foods: FoodHit[] = page?.foods ?? [];
  const more = async () => {
    const isWanted = latest();
    try {
      const next = await ask(foods.length);
      if (isWanted()) setPage({ foods: [...foods, ...next.foods], has_more: next.has_more });
    } catch (e) {
      if (isWanted()) setError(errorMessage(e));
    }
  };
  return (
    <>
      <div className="find">
        <input type="search" aria-label="Buscar un alimento" placeholder="Buscar un alimento" value={text} onChange={(e) => setText(e.target.value)} />
        <Picks label="Cuáles" value={filter} onChange={setFilter} options={FILTERS} />
        <select aria-label="Tipo de alimento" value={group} onChange={(e) => setGroup(e.target.value)}>
          <option value="">Todos los tipos</option>
          {groups.data?.map((g) => (
            <option key={g.id} value={g.id}>
              {g.name}
            </option>
          ))}
        </select>
      </div>
      <Problem text={error} />
      {!page && !error && <p className="loading">Cargando…</p>}
      {page && foods.length === 0 && (
        <p role="status">
          {filter === "own" && !wanted ? "Todavía no has añadido ninguno. Escribe el primero desde su etiqueta con «Nuevo alimento»." : "Ningún alimento con ese filtro."}
        </p>
      )}
      <ul className="rows" aria-label="Alimentos">
        {foods.map((f) => (
          <li key={f.id}>
            <button type="button" onClick={() => setOpen(f.id)}>
              <b>{f.name}</b>
              <span>{f.blocked ?? hitText(f)}</span>
              {(f.source !== "included" || f.at_home) && <em>{[f.source !== "included" && "Tuyo", f.at_home && "En casa"].filter(Boolean).join(", ")}</em>}
            </button>
          </li>
        ))}
      </ul>
      {page?.has_more && (
        <button type="button" className="btn dish-more" onClick={() => void more()}>
          Ver más
        </button>
      )}
      {open && <FoodLayer key={open} foodId={open} today={props.today} onClose={() => setOpen(undefined)} onChanged={() => setVersion((v) => v + 1)} />}
      {props.creating && (
        <OwnFoodForm
          onClose={() => props.onCreating(false)}
          onSaved={(s) => {
            props.onCreating(false);
            setVersion((v) => v + 1);
            setOpen(s.food.id);
          }}
        />
      )}
    </>
  );
}
