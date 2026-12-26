// One line of the list: which meals ask for it, how much, its section and its price.
import { useCallback, useState } from "react";
import type { ShoppingGroup } from "../../../ipc/bindings/ShoppingGroup";
import type { ShoppingDetail } from "../../../ipc/bindings/food/ShoppingDetail";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { dayLabel } from "../../../shared/dates";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { PriceForm } from "../foods/PriceForm";
import { roundText, SHOP_GROUPS, SHOP_ORDER } from "../labels";
import { moneyText } from "../toolLabels";

export function ItemLayer(props: { id: number; today: string; onClose: () => void; onChanged: () => void }) {
  const { data, error, reload } = useLoad(useCallback(() => foodApi.getShoppingItem(props.id), [props.id]));
  const [fresh, setFresh] = useState<ShoppingDetail>();
  const d = fresh ?? data;
  return (
    <Layer label={d?.name ?? "Línea de la compra"} onClose={props.onClose}>
      <div className="layer-form tool-sheet" data-module="food">
        <Problem text={error} />
        {!d && !error && <p className="loading">Cargando…</p>}
        {d && (
          <Detail
            key={`${d.fixed}`}
            detail={d}
            today={props.today}
            onChanged={(x) => {
              setFresh(x);
              props.onChanged();
            }}
            onPrice={() => {
              setFresh(undefined);
              reload();
              props.onChanged();
            }}
          />
        )}
      </div>
    </Layer>
  );
}

function Detail(props: { detail: ShoppingDetail; today: string; onChanged: (d: ShoppingDetail) => void; onPrice: () => void }) {
  const { detail: d } = props;
  const [amount, setAmount] = useState<number | null>(d.fixed ?? (d.planned === null ? null : Math.round(d.planned)));
  const { busy, error, act } = useAct();
  const text = (n: number) => `${roundText(n)} ${d.unit}`;
  const state = d.note === "cooked" ? ", ya cocinado" : d.note === "edible" ? ", limpio" : "";
  return (
    <>
      <h1>{d.name}</h1>
      {d.detail && <p className="muted">Calculado con «{d.detail}».</p>}
      <Problem text={error} />
      {d.uses.length > 0 && (
        <section aria-label="Para qué es">
          <h2>Para qué es</h2>
          <ul className="rows">
            {d.uses.map((u, i) => (
              <li key={i} className="row-line">
                <span>
                  <b>{u.meal_name}</b>
                  {dayLabel(u.date)}, {u.slot_name.toLowerCase()}
                </span>
                <em>{text(u.amount)}</em>
              </li>
            ))}
          </ul>
        </section>
      )}
      {d.food_id !== null && (
        <section aria-label="Cuánto comprar">
          <h2>Cuánto comprar</h2>
          <p>
            {d.planned === null ? "Tus comidas no dicen cuánto. " : `Tus comidas piden ${text(d.planned)}${state}. `}
            {d.home_unknown && "En casa hay algo, sin saber cuánto. "}
            {d.home_amount !== null && `En casa tienes ${text(d.home_amount)}. `}
            {d.to_buy !== null && (d.to_buy > 0 ? `Te faltan ${text(d.to_buy)}.` : "No hace falta comprar.")}
          </p>
          <form
            className="dish-form"
            aria-label="Cantidad a mano"
            onSubmit={(e) => {
              e.preventDefault();
              if (amount !== null) void act(() => foodApi.fixShoppingItem(d.id, amount), props.onChanged);
            }}
          >
            <AmountField label={d.fixed === null ? "Poner otra cantidad" : "Cantidad puesta por ti"} unit={d.unit} value={amount} onChange={setAmount} />
            <button type="submit" className="btn" disabled={busy || amount === null}>
              Fijar
            </button>
            {d.fixed !== null && (
              <button type="button" className="btn-text" disabled={busy} onClick={() => void act(() => foodApi.fixShoppingItem(d.id, null), props.onChanged)}>
                Volver a la calculada
              </button>
            )}
          </form>
        </section>
      )}
      <section aria-label="Sección">
        <h2>Sección</h2>
        <div className="dish-form">
          <label>
            En la lista aparece en
            <select
              value={d.group}
              disabled={busy}
              onChange={(e) => {
                const group = e.target.value as ShoppingGroup;
                void act(() => foodApi.setShoppingSection(d.id, group), props.onChanged);
              }}
            >
              {SHOP_ORDER.map((g) => (
                <option key={g} value={g}>
                  {SHOP_GROUPS[g]}
                </option>
              ))}
            </select>
          </label>
        </div>
      </section>
      {d.food_id !== null && (
        <section aria-label="Precio">
          <h2>Precio</h2>
          {d.cost !== null && <p>Lo que falta comprar sale por unos {moneyText(d.cost, d.currency)}.</p>}
          <PriceForm foodId={d.food_id} unit={d.unit === "ml" ? "ml" : "g"} current={d.price} today={props.today} onSaved={props.onPrice} />
        </section>
      )}
    </>
  );
}
