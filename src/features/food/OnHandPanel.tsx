// "Con lo que tengo": the ingredients the gallery is sorted by. They are remembered.
import { useId, useState } from "react";
import type { OnHand } from "../../ipc/bindings/food/OnHand";
import { plain } from "./labels";

const SHOWN = 10;

export function OnHandPanel(props: { onHand: OnHand; busy: boolean; onChange: (ids: string[]) => void }) {
  const { onHand: o, busy } = props;
  const id = useId();
  const [text, setText] = useState("");
  const wanted = plain(text.trim());
  const chosen = o.chosen.flatMap((x) => o.choices.filter((c) => c.id === x));
  const full = chosen.length >= o.max;
  const found = wanted ? o.choices.filter((c) => !o.chosen.includes(c.id) && plain(c.name).includes(wanted)).slice(0, SHOWN) : [];
  const home = o.choices.filter((c) => c.at_home);
  return (
    <section className="on-hand" aria-label="Con lo que tengo">
      {chosen.length > 0 && (
        <ul className="pills" aria-label="Ingredientes elegidos">
          {chosen.map((c) => (
            <li key={c.id}>
              {c.name}
              <button type="button" aria-label={`Quitar ${c.name}`} disabled={busy} onClick={() => props.onChange(o.chosen.filter((x) => x !== c.id))}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="row">
        <label htmlFor={id}>{chosen.length > 0 ? "Añadir otro" : "¿Qué tienes?"}</label>
        <input id={id} type="search" autoComplete="off" placeholder="Garbanzos, huevo…" disabled={full} value={text} onChange={(e) => setText(e.target.value)} />
        {home.length > 0 && (
          <button type="button" className="btn" disabled={busy} onClick={() => props.onChange(home.slice(0, o.max).map((c) => c.id))}>
            Usar lo que hay en casa
          </button>
        )}
        {chosen.length > 0 && (
          <button type="button" className="btn-text" disabled={busy} onClick={() => props.onChange([])}>
            Quitar todos
          </button>
        )}
      </div>
      {found.length > 0 && (
        <div className="chips" role="group" aria-label="Ingredientes encontrados">
          {found.map((c) => (
            <button
              key={c.id}
              type="button"
              className="btn"
              disabled={busy}
              onClick={() => {
                setText("");
                props.onChange([...o.chosen, c.id]);
              }}
            >
              {c.name}
            </button>
          ))}
        </div>
      )}
      {wanted && found.length === 0 && <p role="status">Ninguna receta usa eso, o no entra en lo que comes.</p>}
      {full && <p className="muted">Son los {o.max} que se pueden elegir.</p>}
      {chosen.length > 0 && <p className="muted">Primero, las que más usan. Lo que falta no cuenta especias ni salsas.</p>}
    </section>
  );
}
