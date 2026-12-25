// Ingredients to confirm: with allergies or a way of eating, only what the user has checked
// is used. Known ones come ticked; the ones that depend on the brand do not.
import { useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Allergen } from "../../ipc/bindings/Allergen";
import type { FoodOrigin } from "../../ipc/bindings/FoodOrigin";
import type { IngredientReview } from "../../ipc/bindings/IngredientReview";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { Chip } from "../onboarding/steps";
import { ALLERGENS, ORIGINS } from "./labels";

type Answer = { on: boolean; origin: FoodOrigin | null; allergens: Allergen[] };

const GROUPS: { title: string; note?: string; is: (i: IngredientReview) => boolean }[] = [
  { title: "Llevan algún alérgeno", is: (i) => i.known && i.allergens.length > 0 },
  { title: "Sin alérgenos propios", is: (i) => i.known && i.allergens.length === 0 },
  {
    title: "Dependen de la marca",
    note: "Mira el envase del que compres antes de marcarlos. Los que dejes sin marcar no se usan.",
    is: (i) => !i.known,
  },
];

export function ReviewLayer(props: { onClose: () => void; onDone: () => void }) {
  const { data, error: loadError } = useLoad(api.listIngredientReviews);
  const [answers, setAnswers] = useState<Record<string, Answer>>({});
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const items = useMemo(() => data ?? [], [data]);
  const answer = (i: IngredientReview): Answer => answers[i.food_id] ?? { on: i.known && i.origin !== null, origin: i.origin, allergens: i.allergens };
  const confirmed = items.flatMap((i) => {
    const { on, origin, allergens } = answer(i);
    return on && origin ? [{ food_id: i.food_id, origin, allergens }] : [];
  });

  const save = async () => {
    setBusy(true);
    setError(undefined);
    try {
      await api.confirmIngredientReviews(confirmed);
      props.onDone();
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };
  return (
    <Layer label="Confirma los ingredientes" onClose={props.onClose}>
      <div className="layer-form reviews">
        <h1>Confirma los ingredientes</h1>
        <p className="lead">Con lo que nos has dicho, solo usamos ingredientes que hayas comprobado tú. Corrige lo que no cuadre y quita la marca de lo que no puedas tomar.</p>
        <p className="banner banner-warn" role="note">
          Son datos orientativos por tipo de alimento. El envase del producto que compres manda siempre, también por trazas.
        </p>
        {loadError && (
          <p className="banner banner-error" role="alert">
            {loadError}
          </p>
        )}
        {!data && !loadError && <p className="loading">Cargando…</p>}
        {data?.length === 0 && <p>No queda ningún ingrediente por confirmar.</p>}
        {GROUPS.map((g) => {
          const list = items.filter(g.is);
          if (list.length === 0) return null;
          return (
            <section key={g.title} aria-label={g.title}>
              <h2>
                {g.title} ({list.length})
              </h2>
              {g.note && <p>{g.note}</p>}
              <ul className="plain-list">
                {list.map((i) => (
                  <Row key={i.food_id} item={i} answer={answer(i)} onChange={(a) => setAnswers((all) => ({ ...all, [i.food_id]: a }))} />
                ))}
              </ul>
            </section>
          );
        })}
        {items.length > 0 && (
          <footer className="reviews-foot">
            {error && (
              <p className="banner banner-error" role="alert">
                {error}
              </p>
            )}
            <button type="button" className="btn btn-primary btn-xl" disabled={busy || confirmed.length === 0} onClick={() => void save()}>
              {confirmed.length === 1 ? "Confirmo este ingrediente" : `Confirmo estos ${confirmed.length}`}
            </button>
          </footer>
        )}
      </div>
    </Layer>
  );
}

const names = (list: Allergen[]) => list.map((x) => ALLERGENS[x].toLowerCase()).join(", ");

/** Without data of the very ingredient, "none" is not known until the user looks at the label. */
function contains(item: IngredientReview, a: Answer): string {
  if (a.allergens.length > 0) return `Contiene ${names(a.allergens)}`;
  if (item.known) return "Sin alérgenos propios";
  if (a.on) return "Sin alérgenos en su etiqueta";
  return item.may_contain.length > 0 ? `Mira la etiqueta: puede llevar ${names(item.may_contain)}` : "No tenemos datos: mira la etiqueta";
}

function Row(props: { item: IngredientReview; answer: Answer; onChange: (a: Answer) => void }) {
  const { item, answer: a, onChange } = props;
  const [open, setOpen] = useState(false);
  return (
    <li>
      <label className="wk-check">
        <input type="checkbox" checked={a.on && a.origin !== null} disabled={a.origin === null} onChange={(e) => onChange({ ...a, on: e.target.checked })} />
        <span>
          {item.name}
          <small>
            {a.origin ? ORIGINS[a.origin] : "Origen sin indicar"}. {contains(item, a)}
          </small>
        </span>
      </label>
      <button type="button" className="btn-text" aria-expanded={open} aria-label={`Corregir ${item.name}`} onClick={() => setOpen(!open)}>
        Corregir
      </button>
      {open && (
        <div className="review-fix">
          <label>
            Origen{" "}
            <select value={a.origin ?? ""} onChange={(e) => onChange({ ...a, origin: (e.target.value || null) as FoodOrigin | null, on: e.target.value !== "" })}>
              <option value="">Elige…</option>
              {Object.entries(ORIGINS).map(([k, label]) => (
                <option key={k} value={k}>
                  {label}
                </option>
              ))}
            </select>
          </label>
          <div className="chips" role="group" aria-label={`Alérgenos de ${item.name}`}>
            {(Object.keys(ALLERGENS) as Allergen[]).map((x) => (
              <Chip key={x} pressed={a.allergens.includes(x)} onClick={() => onChange({ ...a, allergens: a.allergens.includes(x) ? a.allergens.filter((y) => y !== x) : [...a.allergens, x] })}>
                {ALLERGENS[x]}
              </Chip>
            ))}
          </div>
        </div>
      )}
    </li>
  );
}
