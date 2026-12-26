// The price of a food, written by the user. The previous ones are kept with their date.
import { useCallback, useState } from "react";
import type { FoodPrice } from "../../../ipc/bindings/food/FoodPrice";
import type { FoodUnit } from "../../../ipc/bindings/food/FoodUnit";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { AmountField } from "../AmountField";
import { moneyText, shortDate } from "../toolLabels";

const priceText = (p: FoodPrice) => `${moneyText(p.price, p.currency)} por ${p.per === "kg" ? "kilo" : "litro"}`;

export function PriceForm(props: { foodId: string; unit: FoodUnit; current: FoodPrice | null; today: string; onSaved: () => void }) {
  const { current } = props;
  const per = current?.per ?? (props.unit === "g" ? "kg" : "l");
  const [price, setPrice] = useState<number | null>(null);
  const [note, setNote] = useState("");
  const { busy, error, act } = useAct();
  return (
    <>
      <p>{current ? `${priceText(current)}${current.note ? `, ${current.note}` : ""}.` : "Sin precio. La app no busca precios: escribe el que pagas."}</p>
      <Problem text={error} />
      <form
        className="dish-form"
        aria-label="Precio nuevo"
        onSubmit={(e) => {
          e.preventDefault();
          if (price === null) return;
          void act(
            () => foodApi.addPrice({ food_id: props.foodId, price, per, note: note.trim() || null, date: props.today }),
            () => {
              setPrice(null);
              setNote("");
              props.onSaved();
            },
          );
        }}
      >
        <AmountField label={per === "kg" ? "Precio por kilo" : "Precio por litro"} value={price} onChange={setPrice} />
        <label>
          Dónde
          <input value={note} maxLength={120} placeholder="Mercado, súper…" onChange={(e) => setNote(e.target.value)} />
        </label>
        <button type="submit" className="btn" disabled={busy || price === null}>
          Guardar precio
        </button>
      </form>
      {current && <Before key={`${current.price}-${current.recorded_on}`} foodId={props.foodId} />}
    </>
  );
}

function Before({ foodId }: { foodId: string }) {
  const { data } = useLoad(useCallback(() => foodApi.listPrices(foodId), [foodId]));
  if (!data || data.length < 2) return null;
  return (
    <Fold summary={`Todos los precios (${data.length})`}>
      <ul>
        {data.map((p, i) => (
          <li key={i}>
            {p.recorded_on ? shortDate(p.recorded_on) : "Sin fecha"}: {priceText(p)}
            {p.note && `, ${p.note}`}
          </li>
        ))}
      </ul>
    </Fold>
  );
}
