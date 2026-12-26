// En casa: what the user says there is. It is taken off the list and used up when a planned
// meal is eaten.
import { useState } from "react";
import type { FoodAtHome } from "../../../ipc/bindings/food/FoodAtHome";
import type { FoodHit } from "../../../ipc/bindings/food/FoodHit";
import type { Pantry } from "../../../ipc/bindings/food/Pantry";
import type { PantryChangeKind } from "../../../ipc/bindings/food/PantryChangeKind";
import { foodApi } from "../../../ipc/foodApi";
import { EmptyState } from "../../../app/EmptyState";
import { Problem, useAct } from "../../../shared/bits";
import { moment } from "../../../shared/dataForms";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { FoodPicker } from "../foods/FoodPicker";
import { roundText } from "../labels";
import { PreparedList } from "../prep/PreparedList";

const CHANGES: Record<PantryChangeKind, string> = { bought: "Comprado", used: "Gastado", adjusted: "Cambiado a mano" };

export function HomeTab() {
  const first = useLoad(foodApi.getPantry);
  const guide = useLoad(foodApi.getKeepingGuide);
  const [fresh, setFresh] = useState<Pantry>();
  const [adding, setAdding] = useState<FoodHit>();
  const [editing, setEditing] = useState<string>();
  const { busy, error, act } = useAct();
  const p = fresh ?? first.data;
  return (
    <>
      <Problem text={error ?? first.error} />
      {adding ? (
        <AtHomeForm
          name={adding.name}
          unit={adding.unit}
          first={p?.items.find((i) => i.food_id === adding.id)}
          onClose={() => setAdding(undefined)}
          onSave={(quantity, note) => foodApi.setPantry(adding.id, quantity, note)}
          onSaved={(x) => {
            setFresh(x);
            setAdding(undefined);
          }}
        />
      ) : (
        <FoodPicker label="Añadir algo que tienes" any onPick={setAdding} />
      )}
      {!p && !first.error && <p className="loading">Cargando…</p>}
      {p && p.items.length === 0 && p.prepared.length === 0 && (
        <EmptyState title="Nada apuntado en casa">Lo que digas que tienes se resta de la lista. Con cantidad, se va gastando al registrar tus comidas.</EmptyState>
      )}
      {p && p.items.length > 0 && (
        <section aria-label="Lo que hay">
          <h2>Lo que hay</h2>
          <ul className="rows">
            {p.items.map((i) =>
              editing === i.food_id ? (
                <li key={i.food_id}>
                  <AtHomeForm
                    name={i.name}
                    unit={i.unit}
                    first={i}
                    onClose={() => setEditing(undefined)}
                    onSave={(quantity, note) => foodApi.setPantry(i.food_id, quantity, note)}
                    onSaved={(x) => {
                      setFresh(x);
                      setEditing(undefined);
                    }}
                  />
                </li>
              ) : (
                <li key={i.food_id} className="row-line">
                  <span>
                    <b>{i.name}</b>
                    {i.quantity === null ? "Hay, sin saber cuánto" : `${roundText(i.quantity)} ${i.unit}`}
                    {i.note && `. ${i.note}`}
                  </span>
                  <div className="row">
                    <button type="button" className="btn-text" aria-label={`Cambiar ${i.name}`} onClick={() => setEditing(i.food_id)}>
                      Cambiar
                    </button>
                    <button type="button" className="btn-text" disabled={busy} aria-label={`${i.name}: gastado`} onClick={() => void act(() => foodApi.removePantry(i.food_id, true), setFresh)}>
                      Gastado
                    </button>
                    <button type="button" className="link-btn" disabled={busy} aria-label={`Quitar ${i.name} de casa`} onClick={() => void act(() => foodApi.removePantry(i.food_id, false), setFresh)}>
                      ×
                    </button>
                  </div>
                </li>
              ),
            )}
          </ul>
        </section>
      )}
      {p && p.prepared.length > 0 && (
        <section aria-label="Ya preparado">
          <h2>Ya preparado</h2>
          <PreparedList
            prepared={p.prepared}
            guide={guide.data}
            onChanged={() => {
              setFresh(undefined);
              first.reload();
            }}
          />
        </section>
      )}
      {p && p.changes.length > 0 && (
        <Fold summary="Lo último que ha cambiado">
          <ul>
            {p.changes.map((c) => (
              <li key={c.id}>
                {moment(c.at)}. {CHANGES[c.kind]}: {c.name}, {c.quantity < 0 ? "−" : "+"}
                {roundText(Math.abs(c.quantity))} {c.unit}
              </li>
            ))}
          </ul>
        </Fold>
      )}
    </>
  );
}

function AtHomeForm(props: {
  name: string;
  unit: string;
  first: FoodAtHome | undefined;
  onSave: (quantity: number | null, note: string | null) => Promise<Pantry>;
  onSaved: (p: Pantry) => void;
  onClose: () => void;
}) {
  const [quantity, setQuantity] = useState<number | null>(props.first?.quantity ?? null);
  const [note, setNote] = useState(props.first?.note ?? "");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      aria-label={`${props.name} en casa`}
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => props.onSave(quantity, note.trim() || null), props.onSaved);
      }}
    >
      <h3>{props.name}</h3>
      <div className="pair">
        <AmountField label="Cuánto hay" unit={props.unit} hint="En blanco si no lo sabes" value={quantity} onChange={setQuantity} />
        <label>
          Nota, si quieres
          <input value={note} maxLength={120} placeholder="Abierto, en el congelador…" onChange={(e) => setNote(e.target.value)} />
        </label>
      </div>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar
        </button>
        <button type="button" className="btn-text" onClick={props.onClose}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
