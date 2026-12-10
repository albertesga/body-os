// Pure edits of one muscle's selection. Rust re-validates everything; these only
// keep the UI consistent (one reference, alternatives pointing at selected exercises).
import type { SelectionEntry } from "../../ipc/bindings/SelectionEntry";
import type { SelectionRole } from "../../ipc/bindings/SelectionRole";

export function addEntry(entries: SelectionEntry[], exerciseId: string, role: SelectionRole = "secondary"): SelectionEntry[] {
  if (entries.some((e) => e.exercise_id === exerciseId)) return entries;
  return normalize([...entries, { exercise_id: exerciseId, role, alternative_for: null }], role === "reference" ? exerciseId : undefined);
}

export function removeEntry(entries: SelectionEntry[], exerciseId: string): SelectionEntry[] {
  return normalize(entries.filter((e) => e.exercise_id !== exerciseId));
}

/** Sets a role. Choosing a new reference demotes the previous one to secondary. */
export function setRole(entries: SelectionEntry[], exerciseId: string, role: SelectionRole): SelectionEntry[] {
  return normalize(
    entries.map((e) => (e.exercise_id === exerciseId ? { ...e, role, alternative_for: role === "alternative" ? e.alternative_for : null } : e)),
    role === "reference" ? exerciseId : undefined,
  );
}

export function setAlternativeFor(entries: SelectionEntry[], exerciseId: string, target: string | null): SelectionEntry[] {
  return normalize(entries.map((e) => (e.exercise_id === exerciseId ? { ...e, alternative_for: target } : e)));
}

function normalize(entries: SelectionEntry[], keepReference?: string): SelectionEntry[] {
  const fixed = entries.map((e) => (e.role === "reference" && keepReference && e.exercise_id !== keepReference ? { ...e, role: "secondary" as const } : e));
  const anchors = new Set(fixed.filter((e) => e.role !== "alternative").map((e) => e.exercise_id));
  return fixed.map((e) => (e.role === "alternative" && e.alternative_for && !anchors.has(e.alternative_for) ? { ...e, alternative_for: null } : e));
}
