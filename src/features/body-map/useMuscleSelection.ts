import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";

/**
 * Muscle selection persisted in SQLite. Updates are optimistic and saved on every
 * change, in order. When the last queued save settles, the UI is reconciled with
 * what the database holds, so a failed save never leaves UI and storage apart.
 * Callers must not allow changes until `loaded` is true (a save replaces the set).
 */
export function useMuscleSelection() {
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string>();
  const saved = useRef<string[]>([]);
  const queue = useRef<Promise<void>>(Promise.resolve());
  const latest = useRef(0);

  useEffect(() => {
    let alive = true;
    api.getMuscleSelection().then(
      (ids) => {
        if (!alive) return;
        saved.current = ids;
        setSelected(new Set(ids));
        setLoaded(true);
      },
      (e) => alive && setError(errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  }, []);

  const update = useCallback((next: Set<string>) => {
    setSelected(next);
    setError(undefined);
    const ids = [...next].sort();
    const ticket = ++latest.current;
    queue.current = queue.current.then(async () => {
      let failed: string | undefined;
      try {
        saved.current = await api.setMuscleSelection(ids);
      } catch (e) {
        failed = `No se ha podido guardar la selección. ${errorMessage(e)}`;
      }
      if (failed) setError(failed);
      if (failed || ticket === latest.current) setSelected(new Set(saved.current));
    });
  }, []);

  return { selected, update, loaded, error };
}
