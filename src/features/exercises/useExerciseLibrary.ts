import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseLibrary } from "../../ipc/bindings/ExerciseLibrary";
import type { SelectionEntry } from "../../ipc/bindings/SelectionEntry";

/** Loads the library from Rust and exposes the actions. Every action returns the
 * error message (or undefined) so forms can show it; the data always reflects what
 * Rust holds. */
export function useExerciseLibrary() {
  const [library, setLibrary] = useState<ExerciseLibrary>();
  const [error, setError] = useState<string>();
  const alive = useRef(true);

  const reload = useCallback(async () => {
    try {
      const lib = await api.getExerciseLibrary();
      if (alive.current) setLibrary(lib);
    } catch (e) {
      if (alive.current) setError(errorMessage(e));
    }
  }, []);

  useEffect(() => {
    alive.current = true;
    api.getExerciseLibrary().then(
      (lib) => alive.current && setLibrary(lib),
      (e) => alive.current && setError(errorMessage(e)),
    );
    return () => {
      alive.current = false;
    };
  }, []);

  const byId = useMemo(() => new Map((library?.exercises ?? []).map((e) => [e.id, e])), [library]);

  const run = useCallback(
    async (action: () => Promise<unknown>) => {
      try {
        await action();
        await reload();
        return undefined;
      } catch (e) {
        return errorMessage(e);
      }
    },
    [reload],
  );

  return {
    library,
    error,
    byId,
    reload,
    setFavorite: (id: string, favorite: boolean) => run(() => api.setExerciseFavorite(id, favorite)),
    setMuscleExercises: (muscleId: string, entries: SelectionEntry[]) => run(() => api.setMuscleExercises(muscleId, entries)),
    archiveCustom: (id: string, archived: boolean) => run(() => api.setCustomExerciseArchived(id, archived)),
    saveCustom: async (id: string | null, input: Parameters<typeof api.saveCustomExercise>[1]): Promise<{ exercise?: Exercise; error?: string; field?: string }> => {
      try {
        const exercise = await api.saveCustomExercise(id, input);
        await reload();
        return { exercise };
      } catch (e) {
        const field = typeof e === "object" && e && "field" in e ? ((e as { field?: string | null }).field ?? undefined) : undefined;
        return { error: errorMessage(e), field };
      }
    },
  };
}

export type ExerciseLibraryApi = ReturnType<typeof useExerciseLibrary>;
