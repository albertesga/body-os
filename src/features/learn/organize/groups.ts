import type { TreeNode } from "../../../ipc/bindings/learn/TreeNode";

/** `option` is the name moved to the right by its depth, for the lists of a select. */
export type Group = TreeNode & { path: string; depth: number; option: string };

/** The nodes in use with the ones they are inside of: "Vocabulario › Phrasal verbs". In the
 * order of a tree. */
export function groupsOf(nodes: TreeNode[], archived = false): Group[] {
  const byId = new Map(nodes.map((n) => [n.id, n]));
  const pathOf = (n: TreeNode): string => {
    const parent = n.parentId === null ? undefined : byId.get(n.parentId);
    return parent ? `${pathOf(parent)} › ${n.name}` : n.name;
  };
  const depthOf = (n: TreeNode): number => {
    const parent = n.parentId === null ? undefined : byId.get(n.parentId);
    return parent ? depthOf(parent) + 1 : 0;
  };
  return nodes
    .filter((n) => n.archived === archived)
    .map((n) => {
      const depth = depthOf(n);
      return { ...n, path: pathOf(n), depth, option: "\u2003".repeat(depth) + n.name };
    })
    .sort((a, b) => a.path.localeCompare(b.path, "es"));
}

/** A node and all that is inside it: where it can't be put. */
export function insideOf(nodes: TreeNode[], id: number): number[] {
  return [id, ...nodes.filter((n) => n.parentId === id).flatMap((n) => insideOf(nodes, n.id))];
}
