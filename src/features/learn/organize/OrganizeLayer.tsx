// Topics, collections and tags of the user: how the cards are ordered. Archiving one never
// archives its cards.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { GroupKind } from "../../../ipc/bindings/learn/GroupKind";
import type { Organization } from "../../../ipc/bindings/learn/Organization";
import type { Tag } from "../../../ipc/bindings/learn/Tag";
import type { TreeNode } from "../../../ipc/bindings/learn/TreeNode";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";
import { cardsText } from "../labels";
import { groupsOf, insideOf, type Group } from "./groups";

const organization = () => tools.getOrganization();
const WORDS: Record<GroupKind, { title: string; about: string; add: string; root: string }> = {
  topic: { title: "Temas", about: "De qué trata cada tarjeta. Los del camino están aquí también.", add: "Nuevo tema", root: "No está dentro de otro" },
  collection: { title: "Colecciones", about: "Para juntar tarjetas de temas distintos: un viaje, una charla, un examen.", add: "Nueva colección", root: "No está dentro de otra" },
};

export function OrganizeLayer({ state, onClose }: { state: LearnState; onClose: () => void }) {
  const load = useLoad(organization);
  const [saved, setSaved] = useState<Organization>();
  const o = saved ?? load.data;
  return (
    <Layer label="Ordenar las tarjetas" onClose={onClose}>
      <div className="wide-sheet narrow">
        <h1>Ordenar las tarjetas</h1>
        <Problem text={load.error} />
        {o && (
          <>
            <Groups kind="topic" nodes={o.topics} state={state} onSaved={setSaved} />
            <Groups kind="collection" nodes={o.collections} state={state} onSaved={setSaved} />
            <section>
              <h2>Etiquetas</h2>
              <p className="muted">Se ponen en la ficha de cada tarjeta. Si a una le das el nombre de otra, se juntan.</p>
              <ul className="rows">
                {o.tags.map((t) => (
                  <TagRow key={`${t.id}-${t.name}`} tag={t} onSaved={setSaved} />
                ))}
              </ul>
            </section>
          </>
        )}
      </div>
    </Layer>
  );
}

function Groups({ kind, nodes, state, onSaved }: { kind: GroupKind; nodes: TreeNode[]; state: LearnState; onSaved: (o: Organization) => void }) {
  const [editing, setEditing] = useState<TreeNode | "new" | null>(null);
  const { busy, error, act } = useAct();
  const words = WORDS[kind];
  const old = groupsOf(nodes, true);
  const archive = (g: Group, archived: boolean) => {
    const { id, name, parentId, domainId, description } = g;
    return act(() => tools.saveGroup({ kind, id, name, parentId, domainId, description, archived }), onSaved);
  };
  const row = (g: Group) => (
    <li key={g.id} className="row-line" style={{ paddingLeft: g.archived ? 0 : g.depth * 26 }}>
      <span>
        <b>{g.archived ? g.path : g.name}</b> {g.itemCount > 0 && cardsText(g.itemCount)}
      </span>
      <div className="row">
        {!g.archived && (
          <button type="button" className="btn" disabled={busy} aria-label={`Cambiar ${g.path}`} onClick={() => setEditing(g)}>
            Cambiar
          </button>
        )}
        <button type="button" className="btn-text" disabled={busy} aria-label={`${g.archived ? "Recuperar" : "Archivar"} ${g.path}`} onClick={() => void archive(g, !g.archived)}>
          {g.archived ? "Recuperar" : "Archivar"}
        </button>
      </div>
    </li>
  );
  return (
    <section>
      <h2>{words.title}</h2>
      <p className="muted">{words.about}</p>
      <Problem text={error} />
      {editing ? (
        <GroupForm
          kind={kind}
          node={editing === "new" ? null : editing}
          nodes={nodes}
          state={state}
          onCancel={() => setEditing(null)}
          onSaved={(o) => {
            setEditing(null);
            onSaved(o);
          }}
        />
      ) : (
        <>
          <ul className="rows">{groupsOf(nodes).map(row)}</ul>
          <button type="button" className="btn" onClick={() => setEditing("new")}>
            {words.add}
          </button>
          {old.length > 0 && (
            <Fold summary={`Archivados (${old.length})`}>
              <ul className="rows">{old.map(row)}</ul>
            </Fold>
          )}
        </>
      )}
    </section>
  );
}

function GroupForm(props: { kind: GroupKind; node: TreeNode | null; nodes: TreeNode[]; state: LearnState; onSaved: (o: Organization) => void; onCancel: () => void }) {
  const { kind, node, nodes } = props;
  const words = WORDS[kind];
  const [name, setName] = useState(node?.name ?? "");
  const [parentId, setParentId] = useState(node?.parentId ?? null);
  const [domainId, setDomainId] = useState(node?.domainId ?? null);
  const { busy, error, act } = useAct();
  const own = node ? insideOf(nodes, node.id) : [];
  // The one it has is offered too, although the user no longer studies it.
  const domains = props.state.domains.filter((d) => d.id === node?.domainId || chosenDomains(props.state).includes(d));
  return (
    <form
      className="mini-form"
      aria-label={node ? `Cambiar ${node.name}` : words.add}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.saveGroup({ kind, id: node?.id ?? null, name, parentId, domainId, description: node?.description ?? "", archived: false }), props.onSaved);
      }}
    >
      <label>
        Nombre
        <input autoFocus value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <div className="pair">
        <label>
          Dentro de
          <select value={parentId ?? ""} onChange={(e) => setParentId(e.target.value ? Number(e.target.value) : null)}>
            <option value="">{words.root}</option>
            {groupsOf(nodes)
              .filter((g) => !own.includes(g.id))
              .map((g) => (
                <option key={g.id} value={g.id}>
                  {g.option}
                </option>
              ))}
          </select>
        </label>
        {kind === "topic" && (
          <label>
            De qué
            <select value={domainId ?? ""} onChange={(e) => setDomainId(e.target.value || null)}>
              <option value="">De todo un poco</option>
              {domains.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </select>
          </label>
        )}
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

function TagRow({ tag: t, onSaved }: { tag: Tag; onSaved: (o: Organization) => void }) {
  const [name, setName] = useState<string>();
  const { busy, error, act } = useAct();
  if (name === undefined)
    return (
      <li className="row-line">
        <span>
          <b>{t.name}</b> {cardsText(t.itemCount)}
        </span>
        <button type="button" className="btn" aria-label={`Cambiar la etiqueta ${t.name}`} onClick={() => setName(t.name)}>
          Cambiar el nombre
        </button>
      </li>
    );
  return (
    <li>
      <form
        className="mini-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void act(() => tools.renameTag(t.id, name), onSaved);
        }}
      >
        <label>
          Nombre de la etiqueta
          <input autoFocus value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <Problem text={error} />
        <div className="row">
          <button type="submit" className="btn btn-primary" disabled={busy}>
            Guardar
          </button>
          <button type="button" className="btn-text" onClick={() => setName(undefined)}>
            Cancelar
          </button>
        </div>
      </form>
    </li>
  );
}
