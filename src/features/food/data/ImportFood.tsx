// Foods, dishes or records from a file: what would come out of it, before anything is saved.
import { useState } from "react";
import type { FoodImportChoice } from "../../../ipc/bindings/food/FoodImportChoice";
import type { FoodImported } from "../../../ipc/bindings/food/FoodImported";
import type { FoodImportKind } from "../../../ipc/bindings/food/FoodImportKind";
import { foodApi } from "../../../ipc/foodApi";
import { Problem, useAct } from "../../../shared/bits";
import { Fold } from "../../../shared/Fold";
import { countText, listText, shortDate } from "../toolLabels";

const CSV = `name,basis,energy_kcal,protein,carbohydrate_available,fat_total
Queso fresco,100g,98,11,3,4.5`;
const WHAT: Record<FoodImportKind, [string, string]> = {
  foods: ["alimento", "alimentos"],
  product: ["producto", "productos"],
  dishes: ["plato", "platos"],
  log: ["registro", "registros"],
};

export function ImportFood() {
  const [choice, setChoice] = useState<FoodImportChoice | null>(null);
  const [done, setDone] = useState<FoodImported>();
  const { busy, error, act } = useAct();
  return (
    <section>
      <h3>Importar</h3>
      <Problem text={error} />
      {choice ? (
        <Preview
          key={choice.choice}
          choice={choice}
          onDone={(r) => {
            setDone(r);
            setChoice(null);
          }}
          onCancel={() => setChoice(null)}
        />
      ) : (
        <>
          <p>Alimentos en CSV, un producto de Open Food Facts en JSON, o platos y registros exportados de Food OS o de aquí. Primero ves qué entraría.</p>
          {done && (
            <p className="banner banner-ok" role="status">
              {done.created === 0 ? "No ha entrado nada nuevo." : `${countText(done.created, ...WHAT[done.kind])} ${done.created === 1 ? "añadido" : "añadidos"}.`}
              {done.skipped > 0 && ` ${done.skipped} ya estaban o se han dejado fuera.`}
            </p>
          )}
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() => {
              setDone(undefined);
              void act(foodApi.pickImport, setChoice);
            }}
          >
            Elegir un fichero
          </button>
          <Fold summary="Cómo tiene que ser el CSV de alimentos">
            <p>Una fila por alimento, con sus valores por 100 g o por 100 ml:</p>
            <pre>{CSV}</pre>
          </Fold>
        </>
      )}
    </section>
  );
}

function Preview(props: { choice: FoodImportChoice; onDone: (r: FoodImported) => void; onCancel: () => void }) {
  const { choice: c } = props;
  const [days, setDays] = useState<string[]>([]);
  const [accepted, setAccepted] = useState(false);
  const { busy, error, act } = useAct();
  const words = WHAT[c.kind];
  const nothing = c.new === 0 && days.length === 0;
  return (
    <div className="preview" role="group" aria-label={`Lo que hay en ${c.file}`}>
      <p>
        <b>{c.file}</b>: {c.new === 0 ? "nada nuevo que añadir" : `${countText(c.new, ...words)} que se pueden añadir`}
        {c.already > 0 && `, ${c.already} que ya tienes`}
        {c.errors > 0 && `, ${c.errors} con un problema`}.
      </p>
      {c.sample.length > 0 && <p className="muted">Por ejemplo: {listText(c.sample.map((s) => `«${s}»`))}.</p>}
      {c.issues.length > 0 && (
        <Fold summary={`Problemas y avisos (${c.errors + c.warnings})`}>
          <ul>
            {c.issues.map((i, n) => (
              <li key={n}>
                {i.place}: {i.message}
                {i.blocks && " No entra."}
              </li>
            ))}
          </ul>
        </Fold>
      )}
      {c.busy_days.length > 0 && (
        <fieldset className="busy-days">
          <legend>Días que ya tienen algo apuntado. Se quedan fuera si no los marcas:</legend>
          {c.busy_days.map((d) => (
            <label key={d} className="wk-check">
              <input type="checkbox" checked={days.includes(d)} onChange={() => setDays(days.includes(d) ? days.filter((x) => x !== d) : [...days, d])} />
              {shortDate(d)}
            </label>
          ))}
        </fieldset>
      )}
      {c.license && (
        <>
          <p>
            Datos de {c.license.source}. Licencia: {c.license.license}. {c.license.attribution}
          </p>
          <label className="wk-check">
            <input type="checkbox" checked={accepted} onChange={(e) => setAccepted(e.target.checked)} />
            Acepto las condiciones de la licencia. La ficha dirá de dónde viene.
          </label>
        </>
      )}
      <Problem text={error} />
      <div className="row">
        <button type="button" className="btn btn-primary" disabled={busy || nothing || (c.license !== null && !accepted)} onClick={() => void act(() => foodApi.commitImport(c.choice, days, accepted), props.onDone)}>
          Añadir
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </div>
  );
}
