export type SelectionMode = "single" | "multi";

/**
 * Result of activating a region (click, Enter or Space).
 * - multi: toggles the region.
 * - single: selects only that region; activating the only selected one clears it.
 * - `additive` (Shift / Cmd / Ctrl) toggles without touching the rest, in any mode.
 */
export function applyActivation(
  selected: ReadonlySet<string>,
  id: string,
  mode: SelectionMode,
  additive: boolean,
): Set<string> {
  if (mode === "multi" || additive) {
    const next = new Set(selected);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    return next;
  }
  if (selected.size === 1 && selected.has(id)) return new Set();
  return new Set([id]);
}
