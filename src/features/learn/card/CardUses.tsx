// When the user has used a card outside the app. It counts as use, never as recall.
import { useState } from "react";
import type { Application } from "../../../ipc/bindings/learn/Application";
import type { CardDetail } from "../../../ipc/bindings/learn/CardDetail";
import { tools } from "../../../ipc/learnTools";
import { todayIso } from "../../../shared/dates";
import { Fold } from "../../../shared/Fold";
import { Problem, useAct } from "../../../shared/bits";
import { longDate } from "../labels";
import { USE } from "./labels";

export function CardUses({ card, onChanged }: { card: CardDetail; onChanged: (c: CardDetail) => void }) {
  const uses = card.card.applications.filter((a) => !a.corrected);
  const [editing, setEditing] = useState<Application | "new" | null>(null);
  if (editing)
    return (
      <UseForm
        cardId={card.card.id}
        use={editing === "new" ? null : editing}
        onCancel={() => setEditing(null)}
        onSaved={(c) => {
          setEditing(null);
          onChanged(c);
        }}
      />
    );
  return (
    <>
      <button type="button" className="btn" onClick={() => setEditing("new")}>
        La he usado
      </button>
      {uses.length > 0 && (
        <Fold summary={`Cuándo la has usado (${uses.length})`} openWhen={uses.length}>
          <ul className="rows">
            {uses.map((u) => (
              <li key={u.id} className="row-line">
                <span>
                  <b>{u.description}</b> {longDate(u.occurredOn)}, {(USE[u.kind] ?? USE.other!).toLowerCase()}
                </span>
                <button type="button" className="btn-text" aria-label={`Corregir «${u.description}»`} onClick={() => setEditing(u)}>
                  Corregir
                </button>
              </li>
            ))}
          </ul>
        </Fold>
      )}
    </>
  );
}

function UseForm(props: { cardId: number; use: Application | null; onSaved: (c: CardDetail) => void; onCancel: () => void }) {
  const { use: u } = props;
  const [description, setDescription] = useState(u?.description ?? "");
  const [kind, setKind] = useState(u?.kind ?? "personal");
  const [day, setDay] = useState(u?.occurredOn ?? todayIso());
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      aria-label="La he usado"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.recordCardUse({ itemId: props.cardId, kind, description, occurredOn: day, correctsId: u?.id ?? null }), props.onSaved);
      }}
    >
      <h2>{u ? "Corregir" : "La he usado"}</h2>
      <label>
        Qué pasó
        <textarea rows={2} autoFocus value={description} placeholder="Se lo dije a un cliente en la reunión" onChange={(e) => setDescription(e.target.value)} />
      </label>
      <div className="pair">
        <label>
          Dónde
          <select value={kind} onChange={(e) => setKind(e.target.value)}>
            {Object.entries(USE).map(([id, label]) => (
              <option key={id} value={id}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Qué día
          <input type="date" value={day} onChange={(e) => setDay(e.target.value)} />
        </label>
      </div>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
