import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";

/**
 * Muscle selection persisted in SQLite. Updates are optimistic and saved on every
 * change, in order; if a save fails the selection reverts to the last saved one.
 */
export function useMuscleSelection() {
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string>();
  const saved = useRef<string[]>([]);
  const queue = useRef<Promise<void>>(Promise.resolve());

  useEffect(() => {
    let alive = true;
    api
      .getMuscleSelection()
      .then((ids) => {
        if (!alive) return;
        saved.current = ids;
        setSelected(new Set(ids));
      })
      .catch((e) => alive && setError(errorMessage(e)))
      .finally(() => alive && setLoaded(true));
    return () => {
      alive = false;
    };
  }, []);

  const update = useCallback((next: Set<string>) => {
    setSelected(next);
    setError(undefined);
    const ids = [...next].sort();
    queue.current = queue.current.then(async () => {
      try {
        saved.current = await api.setMuscleSelection(ids);
      } catch (e) {
        setSelected(new Set(saved.current));
        setError(`No se ha podido guardar la selección. ${errorMessage(e)}`);
      }
    });
  }, []);

  return { selected, update, loaded, error };
}
