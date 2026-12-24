// What the map and the sheet of a card read from the connections.
import type { Graph } from "../../../ipc/bindings/learn/Graph";
import type { GraphEdge } from "../../../ipc/bindings/learn/GraphEdge";
import type { GraphFilter } from "../../../ipc/bindings/learn/GraphFilter";
import type { GraphNode } from "../../../ipc/bindings/learn/GraphNode";
import type { NodeRef } from "../../../ipc/bindings/learn/NodeRef";
import type { TreeNode } from "../../../ipc/bindings/learn/TreeNode";
import { tools } from "../../../ipc/learnTools";
import { RELATION } from "../card/labels";

export const EVERYTHING: GraphFilter = { domainId: null, cardTypeKey: null, relationTypes: [], origin: null, crossDomainOnly: false, includeIsolated: false, center: null, hops: null, maxNodes: null };
/** A card and what it touches. */
export const aroundCard = (id: number): GraphFilter => ({ ...EVERYTHING, center: { kind: "card", id }, hops: 1, includeIsolated: true });

export const keyOf = (n: NodeRef) => `${n.kind}-${n.id}`;

/** A connection as seen from one of its two ends. */
export type CardLink = { edge: GraphEdge; other: GraphNode; outgoing: boolean; text: string };

export function linksOf(g: Graph, node: NodeRef): CardLink[] {
  const here = keyOf(node);
  return g.edges.flatMap((edge) => {
    const outgoing = keyOf(edge.from) === here;
    if (!outgoing && keyOf(edge.to) !== here) return [];
    const end = keyOf(outgoing ? edge.to : edge.from);
    const other = g.nodes.find((n) => keyOf(n) === end);
    return other ? [{ edge, other, outgoing, text: RELATION[edge.relationType][outgoing ? "out" : "in"] }] : [];
  });
}

/** What of the map is shown: all, only the connections of the user, or what is around a node. */
export type Part = "all" | "mine" | NodeRef;
export const partKey = (p: Part) => (typeof p === "string" ? p : keyOf(p));
export const partFrom = (key: string): Part => {
  const [kind, id] = key.split("-");
  return id ? { kind: kind as NodeRef["kind"], id: Number(id) } : (key as "all" | "mine");
};

const filterOf = (domainId: string | null, part: Part): GraphFilter => ({
  ...EVERYTHING,
  domainId,
  ...(part === "mine" && { origin: "manual" as const }),
  ...(typeof part === "object" && { center: part, hops: 2, includeIsolated: true }),
});

/** Above this the names on the drawing can't be read (a convention of the product). */
const READABLE = 24;
const fits = (g: Graph) => !g.truncated && g.nodes.length <= READABLE;

export type MapView = { graph: Graph; part: Part };

/** The part asked for. With none, one that can be read: all of it if it fits, what the user
 * connected, or the topic with most cards. */
export async function readMap(domainId: string | null, asked: Part | null, topics: TreeNode[]): Promise<MapView> {
  const read = async (part: Part) => ({ graph: await tools.getMap(filterOf(domainId, part)), part });
  if (asked) return read(asked);
  const all = await read("all");
  if (fits(all.graph)) return all;
  const mine = await read("mine");
  if (mine.graph.nodes.length > 0 && fits(mine.graph)) return mine;
  const own = topics.filter((t) => !t.archived && t.itemCount > 0 && (!domainId || t.domainId === domainId));
  const [first] = own.sort((a, b) => b.itemCount - a.itemCount);
  return first ? read({ kind: "topic", id: first.id }) : all;
}
