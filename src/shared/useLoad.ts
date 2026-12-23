import { useCallback, useEffect, useState } from "react";
import { errorMessage } from "../ipc/api";

export type Load<T> = { data?: T; error?: string; reload: () => void };

/** Loads one block of a screen. Each block fails on its own, so the rest still shows.
 * `load` must be stable (useCallback or a module function). */
export function useLoad<T>(load: () => Promise<T>): Load<T> {
  const [state, setState] = useState<{ data?: T; error?: string }>({});
  const [version, setVersion] = useState(0);
  useEffect(() => {
    let live = true;
    load().then(
      (data) => live && setState({ data }),
      (e) => live && setState((s) => ({ ...s, error: errorMessage(e) })),
    );
    return () => {
      live = false;
    };
  }, [load, version]);
  return { ...state, reload: useCallback(() => setVersion((v) => v + 1), []) };
}
