// The drawing of the map. Only draws: what it shows comes from Rust. It is loaded when the map
// opens, and the list has the same content for the keyboard and screen readers.
import cytoscape, { type Core, type Position } from "cytoscape";
import { useEffect, useRef } from "react";
import type { Graph } from "../../../ipc/bindings/learn/Graph";
import { RELATION } from "../card/labels";
import { domainLook, lowerFirst } from "../labels";
import { keyOf } from "./graph";

type Props = { graph: Graph; selected: string | null; onSelect: (key: string | null) => void };

const SHAPE = { card: "ellipse", topic: "round-rectangle", source: "diamond" } as const;

export default function MapCanvas({ graph, selected, onSelect }: Props) {
  const host = useRef<HTMLDivElement>(null);
  const core = useRef<Core>(null);
  const pick = useRef(onSelect);
  useEffect(() => {
    pick.current = onSelect;
  });

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const css = getComputedStyle(el);
    const token = (name: string) => css.getPropertyValue(name).trim();
    const [ink, faint, paper] = [token("--text"), token("--line-strong"), token("--bg")];
    // The background of the names keeps the lines from crossing them out.
    const base = { "font-family": css.fontFamily, "font-size": 13, color: ink, "text-background-color": paper, "text-background-opacity": 1, "text-background-padding": "3px" } as const;
    const cy = cytoscape({
      container: el,
      elements: [
        ...graph.nodes.map((n) => ({ data: { id: keyOf(n), label: n.title, kind: n.kind, shape: SHAPE[n.kind], color: domainColor(el, n.domains[0] ?? null) } })),
        ...graph.edges.map((e) => ({ data: { id: e.key, source: keyOf(e.from), target: keyOf(e.to), label: lowerFirst(RELATION[e.relationType].out), own: e.origin === "manual" } })),
      ],
      style: [
        { selector: "node", style: { ...base, label: "data(label)", "background-color": "data(color)", shape: "data(shape)" as "ellipse", width: 24, height: 24, "text-valign": "bottom", "text-margin-y": 6, "text-wrap": "wrap", "text-max-width": "130px" } },
        { selector: 'node[kind = "topic"]', style: { width: 46, height: 30, "font-size": 15, "font-weight": 800 } },
        { selector: "node:selected", style: { "border-width": 4, "border-color": ink } },
        { selector: "edge", style: { width: 1.5, "line-color": faint, "line-style": "dashed", "curve-style": "bezier" } },
        // What the user connected is a full line with its meaning written on it.
        { selector: "edge[?own]", style: { ...base, "font-size": 12, label: "data(label)", width: 3, "line-color": ink, "line-style": "solid", "target-arrow-color": ink, "target-arrow-shape": "triangle" } },
      ],
      // The names count as part of each node, so they do not end up on top of each other.
      layout: { name: "cose", animate: false, randomize: false, nodeDimensionsIncludeLabels: true, idealEdgeLength: () => 60, nodeRepulsion: () => 6000, padding: 20 },
      minZoom: 0.2,
      maxZoom: 2,
    });
    spread(cy);
    // A map of two cards is not drawn as big as the box.
    if (cy.zoom() > 1.3) cy.zoom(1.3).center();
    cy.on("tap", (e) => pick.current(e.target === cy || !e.target.isNode() ? null : e.target.id()));
    core.current = cy;
    return () => {
      cy.destroy();
      core.current = null;
    };
  }, [graph]);

  useEffect(() => {
    core.current?.nodes().unselect();
    if (selected) core.current?.getElementById(selected).select();
  }, [selected, graph]);

  const zoom = (by: number) => {
    const cy = core.current;
    if (cy) cy.zoom({ level: cy.zoom() * by, renderedPosition: { x: cy.width() / 2, y: cy.height() / 2 } });
  };
  return (
    <div className="map-box">
      <div ref={host} className="map-canvas" role="img" aria-label="Dibujo del mapa. La lista tiene lo mismo." />
      <div className="map-zoom">
        <button type="button" aria-label="Acercar" onClick={() => zoom(1.4)}>
          +
        </button>
        <button type="button" aria-label="Alejar" onClick={() => zoom(1 / 1.4)}>
          −
        </button>
        <button type="button" onClick={() => core.current?.fit(undefined, 30)}>
          Ver entero
        </button>
      </div>
    </div>
  );
}

/** Room for the words on the lines of the user, which the layout does not count. */
const WORDS_LENGTH = 140;
function spread(cy: Core) {
  const long = (a: Position, b: Position) => Math.hypot(a.x - b.x, a.y - b.y);
  const lengths = cy.edges("[?own]").map((e) => long(e.source().position(), e.target().position()));
  const by = WORDS_LENGTH / Math.max(1, Math.min(...lengths));
  if (lengths.length === 0 || by <= 1) return;
  cy.nodes().positions((n) => ({ x: n.position("x") * by, y: n.position("y") * by }));
  cy.fit(undefined, 20);
}

/** The colour of a domain in the rest of the app: a canvas can't read the stylesheet. */
function domainColor(host: HTMLElement, domainId: string | null): string {
  const probe = document.createElement("i");
  probe.dataset.domain = domainLook(domainId);
  host.append(probe);
  const color = getComputedStyle(probe).getPropertyValue("--z").trim();
  probe.remove();
  return color;
}
