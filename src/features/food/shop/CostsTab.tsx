// Gasto: an estimate with the prices the user has written. What has no price is said, never
// counted as zero.
import { useCallback, useState } from "react";
import type { FoodCost } from "../../../ipc/bindings/food/FoodCost";
import type { UnpricedFood } from "../../../ipc/bindings/food/UnpricedFood";
import { foodApi } from "../../../ipc/foodApi";
import { EmptyState } from "../../../app/EmptyState";
import { Problem, useAct } from "../../../shared/bits";
import { dayLabel } from "../../../shared/dates";
import { capitalize } from "../../../shared/capitalize";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { FoodLayer } from "../foods/FoodLayer";
import { costText, countText, moneyText } from "../toolLabels";

/** Another one that came from Food OS stays in the list. */
const CURRENCIES: Record<string, string> = { "€": "Euros", $: "Dólares o pesos", "£": "Libras", CHF: "Francos suizos" };

const known = (c: FoodCost) => c.priced > 0;

export function CostsTab(props: { monday: string; today: string }) {
  const { data, error, reload } = useLoad(useCallback(() => foodApi.getCosts(props.monday), [props.monday]));
  const [open, setOpen] = useState<string>();
  const [all, setAll] = useState(false);
  const currency = useAct();
  const w = data?.week_start === props.monday ? data : undefined;
  if (!w) return error ? <Problem text={error} /> : <p className="loading">Cargando…</p>;
  const compared = w.dishes.filter((d) => d.per_serving !== null).sort((a, b) => a.per_serving! - b.per_serving!);
  const missing = all ? w.missing : w.missing.slice(0, 8);
  return (
    <>
      <Problem text={error ?? currency.error} />
      {w.meals.total === 0 && w.shopping.total === 0 && <EmptyState title="Sin comidas esa semana">Aquí sale lo que cuestan las comidas planificadas y su compra.</EmptyState>}
      {w.meals.total > 0 && !known(w.meals) && !known(w.shopping) && (
        <EmptyState title="Aún no has escrito ningún precio">La app no busca precios. Abre un alimento de aquí abajo, o una línea de la lista, y escribe lo que pagas por kilo o por litro.</EmptyState>
      )}
      {(known(w.meals) || known(w.shopping)) && (
        <>
          <dl className="cost-now">
            <div>
              <dt>Lo que falta por comprar</dt>
              <dd>{costText(w.shopping)}</dd>
            </div>
            <div>
              <dt>Las comidas de la semana</dt>
              <dd>{costText(w.meals)}</dd>
            </div>
          </dl>
          <p className="muted">Es una estimación: precio por cantidad, sin contar envases enteros ni lo que se tira.</p>
          <section aria-label="Por día">
            <h2>Por día</h2>
            <ul className="rows">
              {w.days
                .filter((d) => d.meals.length > 0)
                .map((d) => (
                  <li key={d.date}>
                    <div className="row-line">
                      <b>{capitalize(dayLabel(d.date))}</b>
                      <em>{costText(d.cost)}</em>
                    </div>
                    <Fold summary={countText(d.meals.length, "comida", "comidas")}>
                      <ul>
                        {d.meals.map((m) => (
                          <li key={m.meal_id}>
                            {m.slot_name}, {m.name}: {costText(m.cost)}
                          </li>
                        ))}
                      </ul>
                    </Fold>
                  </li>
                ))}
            </ul>
          </section>
        </>
      )}
      {compared.length > 1 && (
        <section aria-label="Tus platos, por precio">
          <h2>Tus platos, por precio</h2>
          <table className="bars-table">
            <thead>
              <tr>
                <th scope="col">Plato</th>
                <th scope="col">Por ración</th>
                <th scope="col">Por 10 g de proteína</th>
              </tr>
            </thead>
            <tbody>
              {compared.map((d, i) => (
                <tr key={i}>
                  <td>{d.name}</td>
                  <td>{moneyText(d.per_serving!, d.cost.currency ?? w.currency)}</td>
                  <td>{d.per_10g_protein === null ? "sin datos" : moneyText(d.per_10g_protein, d.cost.currency ?? w.currency)}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <p className="muted small">Solo salen los platos con todos sus precios.</p>
        </section>
      )}
      {w.missing.length > 0 && (
        <section aria-label="Sin precio">
          <h2>Sin precio</h2>
          <ul className="rows">
            {missing.map((f: UnpricedFood) => (
              <li key={f.id}>
                <button type="button" onClick={() => setOpen(f.id)}>
                  <b>{f.name}</b>
                  {f.has_price && <span>Tiene precio, pero aquí se pesa ya cocinado o de otra forma</span>}
                  <em>{f.has_price ? "Ver" : "Poner precio"}</em>
                </button>
              </li>
            ))}
          </ul>
          {!all && w.missing.length > missing.length && (
            <button type="button" className="btn" onClick={() => setAll(true)}>
              Ver los {w.missing.length}
            </button>
          )}
        </section>
      )}
      <Fold summary="Moneda">
        <div className="dish-form">
          <label>
            Los precios nuevos son en
            <select value={w.currency} disabled={currency.busy} onChange={(e) => void currency.act(() => foodApi.setCurrency(e.target.value), reload)}>
              {[...new Set([...Object.keys(CURRENCIES), w.currency])].map((c) => (
                <option key={c} value={c}>
                  {CURRENCIES[c] ? `${CURRENCIES[c]} (${c})` : c}
                </option>
              ))}
            </select>
          </label>
        </div>
        <p className="muted small">Los precios ya escritos se quedan en su moneda. No se suman monedas distintas.</p>
      </Fold>
      {open && <FoodLayer foodId={open} today={props.today} onClose={() => setOpen(undefined)} onChanged={reload} />}
    </>
  );
}
