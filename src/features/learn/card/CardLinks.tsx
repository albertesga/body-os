// The cards one is connected with and why. Only the user makes connections.
import { useCallback, useState } from "react";
import type { GraphEdge } from "../../../ipc/bindings/learn/GraphEdge";
import type { RelationType } from "../../../ipc/bindings/learn/RelationType";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { CardPicker } from "../CardPicker";
import { aroundCard, linksOf, type CardLink } from "../map/graph";
import { RELATION, RELATIONS } from "./labels";

export function CardLinks({ cardId, title, onOpenCard }: { cardId: number; title: string; onOpenCard: (id: number) => void }) {
  const load = useLoad(useCallback(() => tools.getMap(aroundCard(cardId)), [cardId]));
  const [editing, setEditing] = useState<CardLink | "new" | null>(null);
  const { busy, error, act } = useAct();
  const links = load.data ? linksOf(load.data, { kind: "card", id: cardId }).filter((l) => l.other.kind === "card") : [];
  const done = () => {
    setEditing(null);
    load.reload();
  };
  if (editing) return <LinkForm cardId={cardId} title={title} link={editing === "new" ? null : editing} onSaved={done} onCancel={() => setEditing(null)} />;
  return (
    <section aria-label="Conexiones">
      {links.length > 0 && (
        <>
          <h2>Se conecta con</h2>
          <ul className="rows">
            {links.map((l) => (
              <li key={l.edge.key} className="row-line">
                <span>
                  {l.text}{" "}
                  <button type="button" className="btn-text" onClick={() => onOpenCard(l.other.id)}>
                    {l.other.title}
                  </button>
                  {l.edge.explanation && <p>{l.edge.explanation}</p>}
                </span>
                {l.edge.linkId !== null && (
                  <div className="row">
                    <button type="button" className="btn" disabled={busy} aria-label={`Cambiar la conexión con ${l.other.title}`} onClick={() => setEditing(l)}>
                      Cambiar
                    </button>
                    <button type="button" className="btn-text" disabled={busy} aria-label={`Quitar la conexión con ${l.other.title}`} onClick={() => void act(() => tools.removeLink(l.edge.linkId!), load.reload)}>
                      Quitar
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        </>
      )}
      <Problem text={error ?? load.error} />
      <button type="button" className="btn" onClick={() => setEditing("new")}>
        Conectar con otra
      </button>
    </section>
  );
}

function LinkForm(props: { cardId: number; title: string; link: CardLink | null; onSaved: () => void; onCancel: () => void }) {
  const { link } = props;
  const [other, setOther] = useState(link?.other ?? null);
  const [type, setType] = useState<RelationType>(link?.edge.relationType ?? "related_to");
  /** From this card to the other, or the other way round. */
  const [out, setOut] = useState(link?.outgoing ?? true);
  const [why, setWhy] = useState(link?.edge.explanation ?? "");
  const { busy, error, act } = useAct();
  const save = async () => {
    const here = { kind: "card" as const, id: props.cardId };
    const edge: GraphEdge | undefined = link?.edge;
    if (edge) return tools.updateLink(edge.linkId!, { relationType: type, explanation: why, reverse: out !== link!.outgoing });
    const there = { kind: "card" as const, id: other!.id };
    return tools.createLink({ from: out ? here : there, to: out ? there : here, relationType: type, explanation: why });
  };
  return (
    <form
      className="mini-form"
      aria-label="Conexión"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(save, props.onSaved);
      }}
    >
      <h2>{link ? "Cambiar la conexión" : "Conectar con otra"}</h2>
      {other ? (
        <>
          <label>
            «{props.title}»…
            <select
              value={`${type}-${out ? "out" : "in"}`}
              onChange={(e) => {
                const [t, way] = e.target.value.split("-");
                setType(t as RelationType);
                setOut(way === "out");
              }}
            >
              {RELATIONS.flatMap((r) => {
                const { out: a, in: b } = RELATION[r];
                return [{ id: `${r}-out`, text: a }, ...(a === b ? [] : [{ id: `${r}-in`, text: b }])];
              }).map((o) => (
                <option key={o.id} value={o.id}>
                  {o.text}
                </option>
              ))}
            </select>
          </label>
          <p>
            <b>{other.title}</b>{" "}
            {!link && (
              <button type="button" className="btn-text" onClick={() => setOther(null)}>
                Elegir otra
              </button>
            )}
          </p>
          <label>
            Por qué (si quieres)
            <textarea rows={2} value={why} onChange={(e) => setWhy(e.target.value)} />
          </label>
        </>
      ) : (
        <CardPicker label="Con cuál" exclude={[props.cardId]} onPick={(h) => setOther({ kind: "card", id: h.id, title: h.title, domains: [h.domainId], subtype: h.cardTypeLabel, cardTypeKey: null })} />
      )}
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy || !other}>
          Guardar la conexión
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
