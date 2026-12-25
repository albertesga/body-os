import type { MouseEvent } from "react";

/** For buttons whose second click means something else (copy the next week, undo): a double
 * click counts once. */
export const isFirstClick = (e: MouseEvent) => e.detail < 2;
