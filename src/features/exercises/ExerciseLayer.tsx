import { useState } from "react";
import { api } from "../../ipc/api";
import { Layer } from "../../shared/Layer";
import { useLoad } from "../../shared/useLoad";
import { ExerciseSheet } from "./ExerciseSheet";
import { useExerciseLibrary } from "./useExerciseLibrary";

/** Exercise sheet opened from another screen (today, plan, guided workout, goals). */
export function ExerciseLayer(props: { exerciseId: string; closeLabel?: string; onClose: () => void; onOpenCredits?: () => void }) {
  const lib = useExerciseLibrary();
  const catalog = useLoad(api.listMuscleRegions);
  const [id, setId] = useState(props.exerciseId);
  const exercise = lib.byId.get(id);
  const error = lib.error ?? catalog.error;
  return (
    <Layer label={exercise ? `Ficha: ${exercise.name.es}` : "Ficha del ejercicio"} closeLabel={props.closeLabel ?? "Cerrar ficha"} onClose={props.onClose}>
      {error ? (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      ) : !lib.library || !catalog.data ? (
        <p className="loading">Cargando…</p>
      ) : !exercise ? (
        <p className="loading">Este ejercicio ya no está disponible.</p>
      ) : (
        <ExerciseSheet
          exercise={exercise}
          library={lib.library}
          catalog={catalog.data}
          byId={lib.byId}
          favorite={lib.library.favorites.includes(id)}
          onFavorite={(f) => void lib.setFavorite(id, f)}
          onOpen={setId}
          onOpenCredits={props.onOpenCredits}
        />
      )}
    </Layer>
  );
}
