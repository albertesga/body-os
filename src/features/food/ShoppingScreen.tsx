// Shopping of a week, by section of the shop. The list follows the planned meals; what was
// ticked, removed or added by hand stays.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ShoppingItem } from "../../ipc/bindings/ShoppingItem";
import type { ShoppingWeek } from "../../ipc/bindings/ShoppingWeek";
import { EmptyState } from "../../app/EmptyState";
import { copyText } from "../../shared/copyText";
import { addDays, weekStart, weekTitle } from "../../shared/dates";
import { useLoad } from "../../shared/useLoad";
import { foodApi } from "../../ipc/foodApi";
import { Picks } from "../../shared/bits";
import { Fold } from "../../shared/Fold";
import type { ShoppingFile } from "../../ipc/bindings/food/ShoppingFile";
import { amountText, filledText, roundText, SHOP_GROUPS, SHOP_ORDER } from "./labels";
import { CostsTab } from "./shop/CostsTab";
import { HomeTab } from "./shop/HomeTab";
import { ItemLayer } from "./shop/ItemLayer";
import { countText, listText } from "./toolLabels";

type Tab = "list" | "home" | "costs";
const TABS: { id: Tab; label: string }[] = [
  { id: "list", label: "Lista" },
  { id: "home", label: "En casa" },
  { id: "costs", label: "Gasto" },
];

export function ShoppingScreen(props: { today: string }) {
  const { today } = props;
  const thisWeek = weekStart(today);
  const [monday, setMonday] = useState(thisWeek);
  const [tab, setTab] = useState<Tab>("list");
  const [open, setOpen] = useState<number>();
  const { data, error: loadError, reload } = useLoad(useCallback(() => api.getShoppingList(monday), [monday]));
  /** Ticks on their way to Rust, shown at once. */
  const [local, setLocal] = useState<Record<number, boolean>>({});
  const [adding, setAdding] = useState("");
  const [error, setError] = useState<string>();
  const [note, setNote] = useState<string>();
  const [busy, setBusy] = useState(false);
  const week = data?.week_start === monday ? data : undefined;
  const items = week?.items ?? [];
  const isDone = (i: ShoppingItem) => local[i.id] ?? i.done;
  /** What is already at home is not left to buy. */
  const toBuy = items.filter((i) => !i.at_home);
  const done = toBuy.filter(isDone).length;
  /** Without pending meals, what the user added is still there. */
  const listed = week !== undefined && (week.has_meals || items.length > 0);

  const run = async (job: () => Promise<string | void>) => {
    setBusy(true);
    setError(undefined);
    setNote(undefined);
    try {
      const said = await job();
      if (said) setNote(said);
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  const tick = async (i: ShoppingItem) => {
    const checked = !isDone(i);
    setError(undefined);
    setLocal((l) => ({ ...l, [i.id]: checked }));
    try {
      await api.setShoppingItem(i.id, { checked });
    } catch (e) {
      setLocal((l) => ({ ...l, [i.id]: !checked }));
      setError(errorMessage(e));
    }
  };
  const remove = (i: ShoppingItem) =>
    run(async () => {
      await api.setShoppingItem(i.id, { removed: true });
      reload();
    });
  const restore = (id: number) =>
    run(async () => {
      await api.setShoppingItem(id, { removed: false });
      reload();
    });
  const store = () =>
    run(async () => {
      const r = await foodApi.storeShopping(monday);
      // What was ticked here has been stored: from now on the list says what is left.
      setLocal({});
      reload();
      const kept = r.stored > 0 ? `${countText(r.stored, "cosa guardada", "cosas guardadas")} en casa.` : r.skipped.length > 0 ? "" : "Ya estaba todo guardado.";
      return `${kept} ${r.skipped.length > 0 ? `Sin guardar ${listText(r.skipped)}: no se sabe cuánto es tal como se compra.` : ""}`.trim();
    });
  const save = (format: ShoppingFile) =>
    run(async () => {
      const name = await foodApi.saveShoppingList(monday, format);
      return name ? `Guardada como «${name}».` : undefined;
    });
  const copy = () =>
    run(async () => {
      await copyText(await api.getShoppingText(monday));
      return "Lista copiada.";
    });
  const create = () =>
    run(async () => {
      const r = await api.fillMealWeek(monday, today, false);
      reload();
      return r.created > 0 ? undefined : filledText(r);
    });

  return (
    <main className="page page-pad food-page">
      <header className="page-head">
        <div>
          <h1>Compra</h1>
          <p className="lead">
            {tab !== "home" && weekTitle(monday)}
            {tab === "home" && "Lo que ya tienes no se compra"}
            {tab === "list" && listed && `. ${toBuy.length > 0 && done === toBuy.length ? "Compra hecha" : `${done} de ${toBuy.length} en el carro`}`}
          </p>
        </div>
        <div className="row">
          {tab !== "home" && (
            <div className="segmented" role="group" aria-label="Semana">
              {[
                { from: thisWeek, label: "Esta semana" },
                { from: addDays(thisWeek, 7), label: "La próxima" },
              ].map((w) => (
                <button
                  key={w.from}
                  type="button"
                  aria-pressed={monday === w.from}
                  onClick={() => {
                    setMonday(w.from);
                    setNote(undefined);
                    setError(undefined);
                  }}
                >
                  {w.label}
                </button>
              ))}
            </div>
          )}
          {tab === "list" && items.some((i) => !isDone(i)) && (
            <button type="button" className="btn" disabled={busy} onClick={() => void copy()}>
              Copiar la lista
            </button>
          )}
        </div>
      </header>
      {(error ?? loadError) && (
        <p className="banner banner-error" role="alert">
          {error ?? loadError}
        </p>
      )}
      <div className="find">
        <Picks
          label="Qué ver"
          value={tab}
          options={TABS}
          onChange={(t) => {
            setTab(t);
            setNote(undefined);
            setError(undefined);
            // What is at home or the prices may have changed.
            if (t === "list") reload();
          }}
        />
      </div>
      <p className="shop-note" role="status">
        {note}
      </p>
      {tab === "home" && <HomeTab />}
      {tab === "costs" && <CostsTab monday={monday} today={today} />}
      {tab === "list" && (
        <>
          {!week && !loadError && <p className="loading">Cargando…</p>}
          {week && !week.has_meals && (
            <EmptyState title="No hay comidas que comprar" action={{ label: busy ? "Creando…" : "Crear mis comidas", onClick: () => void (!busy && create()) }}>
              La lista sale sola de las comidas pendientes de esta semana, con las cantidades sumadas.
            </EmptyState>
          )}
          {week && listed && (
            <>
              <Aisles week={week} isDone={isDone} busy={busy} onTick={(i) => void tick(i)} onOpen={(i) => setOpen(i.id)} onRemove={(i) => void remove(i)} />
              {done > 0 && (
                <div className="store-row">
                  <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void store()}>
                    Guardar en casa
                  </button>
                  <p>Lo marcado pasa a «En casa», con sus cantidades. No se cuenta dos veces.</p>
                </div>
              )}
              <form
                className="dish-form"
                aria-label="Añadir a la lista"
                onSubmit={(e) => {
                  e.preventDefault();
                  const name = adding.trim();
                  if (!name) return;
                  void run(async () => {
                    await api.addShoppingItem(monday, name);
                    setAdding("");
                    reload();
                  });
                }}
              >
                <label>
                  Añadir algo más
                  <input value={adding} maxLength={120} placeholder="Café, servilletas…" onChange={(e) => setAdding(e.target.value)} />
                </label>
                <button type="submit" className="btn" disabled={busy || !adding.trim()}>
                  Añadir
                </button>
              </form>
              {week.removed.length > 0 && (
                <Fold summary={`Quitado de la lista (${week.removed.length})`}>
                  <ul className="rows">
                    {week.removed.map((r) => (
                      <li key={r.id} className="row-line">
                        <b>{r.name}</b>
                        <button type="button" className="btn-text" disabled={busy} aria-label={`Volver a poner ${r.name}`} onClick={() => void restore(r.id)}>
                          Volver a poner
                        </button>
                      </li>
                    ))}
                  </ul>
                </Fold>
              )}
              {items.length > 0 && (
                <Fold summary="Guardar la lista en un fichero">
                  <div className="row">
                    <button type="button" className="btn" disabled={busy} onClick={() => void save("text")}>
                      Como texto
                    </button>
                    <button type="button" className="btn" disabled={busy} onClick={() => void save("csv")}>
                      Para hoja de cálculo
                    </button>
                  </div>
                </Fold>
              )}
              <p className="muted small">
                Las cantidades son para tus raciones planificadas. «Ya cocinado» es el peso después de cocer: en seco, el arroz, la pasta y las legumbres pesan bastante menos. «Limpio» no cuenta piel, hueso ni desperdicio.
              </p>
            </>
          )}
          {open !== undefined && <ItemLayer id={open} today={today} onClose={() => setOpen(undefined)} onChanged={reload} />}
        </>
      )}
    </main>
  );
}

const quantityText = (i: ShoppingItem) => {
  if (i.at_home) return "En casa";
  if (i.quantity === null) return "";
  const note = i.note === "cooked" ? " ya cocinado" : i.note === "edible" ? " limpio" : "";
  return `${amountText(i.quantity, i.unit)}${note}${i.fixed ? ", puesto por ti" : ""}`;
};

function Aisles(props: { week: ShoppingWeek; isDone: (i: ShoppingItem) => boolean; busy: boolean; onTick: (i: ShoppingItem) => void; onOpen: (i: ShoppingItem) => void; onRemove: (i: ShoppingItem) => void }) {
  const { week, isDone } = props;
  return (
    <div className="aisles">
      {SHOP_ORDER.map((g) => {
        const list = week.items.filter((i) => i.group === g);
        if (list.length === 0) return null;
        return (
          <section key={g} aria-label={SHOP_GROUPS[g]}>
            <h2>{SHOP_GROUPS[g]}</h2>
            <ul>
              {list.map((i) => (
                <li key={i.id} data-done={isDone(i) || undefined}>
                  <label title={i.detail ?? undefined}>
                    <input type="checkbox" checked={isDone(i)} disabled={i.at_home} onChange={() => props.onTick(i)} />
                    <span>
                      {i.name}
                      {i.home_unknown && <small>En casa hay algo, sin saber cuánto</small>}
                      {i.home_amount !== null && i.home_amount > 0 && !i.at_home && <small>Ya tienes {roundText(i.home_amount)} {i.unit === "ml" || i.unit === "l" ? "ml" : "g"} en casa</small>}
                    </span>
                    <span>{quantityText(i)}</span>
                  </label>
                  <button type="button" className="link-btn" aria-label={`Detalle de ${i.name}`} onClick={() => props.onOpen(i)}>
                    …
                  </button>
                  <button type="button" className="link-btn" disabled={props.busy} aria-label={`Quitar ${i.name} de la lista`} onClick={() => props.onRemove(i)}>
                    ×
                  </button>
                </li>
              ))}
            </ul>
          </section>
        );
      })}
    </div>
  );
}
