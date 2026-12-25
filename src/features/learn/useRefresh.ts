import { useEffect, useRef } from "react";

/** Reads a block again when something it shows was changed from a layer over the screen. The
 * screen keeps its filters and its place. */
export function useRefresh(refresh: number, reload: () => void) {
  const last = useRef(refresh);
  useEffect(() => {
    if (last.current === refresh) return;
    last.current = refresh;
    reload();
  }, [refresh, reload]);
}
