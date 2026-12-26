// The connections between cards, topics and sources: a drawing to move around in, and a list
// with the same. The lines come from the data or from the user; the app makes none up.
import { lazy, Suspense, useCallback, useState } from "react";
import { EmptyState } from "../../../app/EmptyState";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { Graph } from "../../../ipc/bindings/learn/Graph";
import type { GraphNode } from "../../../ipc/bindings/learn/GraphNode";
import type { TreeNode } from "../../../ipc/bindings/learn/TreeNode";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem } from "../../../shared/bits";
import { RELATION } from "../card/labels";
import { chosenDomains } from "../DomainTabs";
import { lowerFirst } from "../labels";
import { groupsOf } from "../organize/groups";
import { useRefresh } from "../useRefresh";
import { keyOf, linksOf, partFrom, partKey, readMap, type Part } from "./graph";

const MapCanvas = lazy(() => import("./MapCanvas"));
const organization = () => tools.getOrganization();

type Open = { onOpenCard: (id: number) => void; onOpenSource: (id: number) => void };

export function MapTab(props: { state: LearnState; refresh: number; onCards: () => void } & Open) {
  const groups = useLoad(organization);
  if (groups.error) return <Problem text={groups.error} />;
  if (!groups.data) return <p className="loading">Cargando…</p>;
  return <Connections {...props} topics={groups.data.topics} />;
}

function Connections(props: { state: LearnState; refresh: number; topics: TreeNode[]; onCards: () => void } & Open) {
  const { topics } = props;
  const domains = chosenDomains(props.state);
  const [domainId, setDomainId] = useState<string | null>(null);
  const [asked, setAsked] = useState<Part | null>(null);
  const [view, setView] = useState<"drawing" | "list">("drawing");
  const [selected, setSelected] = useState<string | null>(null);
  const load = useLoad(useCallback(() => readMap(domainId, asked, topics), [domainId, asked, topics]));
  useRefresh(props.refresh, load.reload);
  const show = (part: Part) => {
    setAsked(part);
    setSelected(typeof part === "object" ? keyOf(part) : null);
  };
  const { graph: g, part } = load.data ?? {};
  const node = g?.nodes.find((n) => keyOf(n) === selected);
  const around = typeof part === "object" && part.kind !== "topic" ? g?.nodes.find((n) => keyOf(n) === keyOf(part)) : undefined;
  return (
    <>
      <div className="find">
        {domains.length > 1 && (
          <Picks
            label="De qué"
            value={domainId ?? ""}
            options={[{ id: "", label: "Todo" }, ...domains.map((d) => ({ id: d.id, label: d.name }))]}
            onChange={(id) => {
              setDomainId(id || null);
              setAsked(null);
              setSelected(null);
            }}
          />
        )}
        <select aria-label="Qué parte del mapa" value={part ? partKey(part) : ""} onChange={(e) => show(partFrom(e.target.value))}>
          {!part && <option value="">Cargando…</option>}
          {around && <option value={keyOf(around)}>Alrededor de «{around.title}»</option>}
          <option value="all">El mapa entero</option>
          <option value="mine">Lo que has conectado tú</option>
          <optgroup label="Un tema">
            {groupsOf(topics)
              .filter((t) => !domainId || t.domainId === domainId)
              .map((t) => (
                <option key={t.id} value={`topic-${t.id}`}>
                  {t.option}
                </option>
              ))}
          </optgroup>
        </select>
        <Picks label="Cómo verlo" value={view} onChange={setView} options={[{ id: "drawing", label: "Dibujo" }, { id: "list", label: "Lista" }]} />
      </div>
      <Problem text={load.error} />
      {!g && !load.error && <p className="loading">Cargando…</p>}
      {g?.truncated && <p>Son {g.totalNodes} elementos y no caben a la vez. Elige un tema o una parte.</p>}
      {g && !g.truncated && g.nodes.length === 0 && (
        <EmptyState title={part === "mine" ? "Todavía no has conectado ninguna tarjeta" : "Todavía no hay conexiones"} action={{ label: "Ir a tus tarjetas", onClick: props.onCards }}>
          Abre una tarjeta, pulsa «Conectar con otra» y elige con cuál y cómo se relacionan. Aquí verás la línea que las une.
        </EmptyState>
      )}
      {g && g.nodes.length > 0 && (
        <>
          <div className="map">
            {view === "drawing" ? (
              <Suspense fallback={<p className="loading">Cargando…</p>}>
                <MapCanvas graph={g} selected={selected} onSelect={setSelected} />
              </Suspense>
            ) : (
              <MapList graph={g} onSelect={setSelected} />
            )}
            <aside aria-label="Lo que has elegido">
              {node ? (
                <Chosen graph={g} node={node} domains={props.state.domains} onSelect={setSelected} onAround={() => show({ kind: node.kind, id: node.id })} {...props} />
              ) : (
                <p className="muted">Elige una tarjeta, un tema o una fuente para ver con qué se conecta.</p>
              )}
            </aside>
          </div>
          {view === "drawing" && <p className="muted">Círculo, una tarjeta. Rectángulo, un tema. Rombo, una fuente. Las líneas continuas son las conexiones que has hecho tú; las discontinuas salen de tus temas y fuentes.</p>}
        </>
      )}
    </>
  );
}

function Chosen(props: { graph: Graph; node: GraphNode; domains: LearnState["domains"]; onSelect: (key: string) => void; onAround: () => void } & Open) {
  const { node } = props;
  const links = linksOf(props.graph, node);
  const name = (id: string) => props.domains.find((d) => d.id === id)?.name ?? id;
  return (
    <>
      <h2>{node.title}</h2>
      <p className="muted">{[node.subtype, ...node.domains.map(name)].join(" · ")}</p>
      <div className="row">
        {node.kind === "card" && (
          <button type="button" className="btn btn-primary" onClick={() => props.onOpenCard(node.id)}>
            Abrir la ficha
          </button>
        )}
        {node.kind === "source" && (
          <button type="button" className="btn btn-primary" onClick={() => props.onOpenSource(node.id)}>
            Abrir la fuente
          </button>
        )}
        <button type="button" className="btn" onClick={props.onAround}>
          Ver a su alrededor
        </button>
      </div>
      <ul className="rows">
        {links.map((l) => (
          <li key={l.edge.key} className="row-line">
            <span>
              {l.text}{" "}
              <button type="button" className="btn-text" onClick={() => props.onSelect(keyOf(l.other))}>
                {l.other.title}
              </button>
              {l.edge.explanation && <p>{l.edge.explanation}</p>}
            </span>
          </li>
        ))}
      </ul>
    </>
  );
}

function MapList({ graph: g, onSelect }: { graph: Graph; onSelect: (key: string) => void }) {
  const name = (n: GraphNode) => (
    <button type="button" className="btn-text" onClick={() => onSelect(keyOf(n))}>
      {n.title}
    </button>
  );
  const byKey = new Map(g.nodes.map((n) => [keyOf(n), n]));
  const alone = g.nodes.filter((n) => linksOf(g, n).length === 0);
  // What the user connected goes first.
  const edges = [...g.edges].sort((a, b) => Number(b.origin === "manual") - Number(a.origin === "manual"));
  return (
    <ul className="rows" aria-label="Conexiones">
      {edges.map((e) => {
        const [from, to] = [byKey.get(keyOf(e.from)), byKey.get(keyOf(e.to))];
        return (
          from &&
          to && (
            <li key={e.key} className="row-line">
              <span>
                {name(from)} {lowerFirst(RELATION[e.relationType].out)} {name(to)}
                {e.origin === "manual" && <b>Conexión tuya</b>}
                {e.explanation && <p>{e.explanation}</p>}
              </span>
            </li>
          )
        );
      })}
      {alone.map((n) => (
        <li key={keyOf(n)} className="row-line">
          <span>{name(n)} no tiene conexiones</span>
        </li>
      ))}
    </ul>
  );
}
