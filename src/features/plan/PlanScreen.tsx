// Plan: the week on top, the sessions below. One screen for what used to be Calendar,
// Plan and Train.
import { useCallback, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { StartWorkout } from "../../ipc/bindings/StartWorkout";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { artUrls } from "../../shared/ExerciseArt";
import { useLoad } from "../../shared/useLoad";
import { CalendarScreen } from "../calendar/CalendarScreen";
import { ExerciseLayer } from "../exercises/ExerciseLayer";
import { RoutinesSection } from "./RoutinesSection";

export function PlanScreen(props: { today: string; onStarted: (w: WorkoutView) => void; onOpenWorkout: (id: number) => void; onOpenCredits: () => void }) {
  const plan = useLoad(api.getPlan);
  const library = useLoad(api.getExerciseLibrary);
  const catalog = useLoad(api.listMuscleRegions);
  const [error, setError] = useState<string>();
  const [sheet, setSheet] = useState<string>();
  const [version, setVersion] = useState(0);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);

  const { reload } = plan;
  const onChanged = useCallback(() => {
    setVersion((v) => v + 1);
    reload();
  }, [reload]);
  const leadOf = (routineId: number | null) => {
    const items = plan.data?.routines.find((r) => r.routine.id === routineId)?.routine.current.items ?? [];
    const known = items.flatMap((i) => byId.get(i.exercise_id) ?? []);
    return known.find((e) => artUrls(e).length > 0) ?? known[0];
  };
  const start = async (input: StartWorkout) => {
    try {
      props.onStarted(await api.startWorkout(input, props.today));
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  return (
    <main className="page plan">
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <CalendarScreen
        today={props.today}
        refreshKey={version}
        leadOf={leadOf}
        onStartWorkout={(entry_id) => void start({ type: "calendar_entry", entry_id })}
        onOpenWorkout={props.onOpenWorkout}
      />
      {catalog.error ? (
        <p className="banner banner-error" role="alert">
          {catalog.error}
        </p>
      ) : (
        catalog.data && (
          <RoutinesSection
            catalog={catalog.data}
            today={props.today}
            onStart={(routine_id) => void start({ type: "routine", routine_id })}
            onOpenExercise={setSheet}
            onChanged={onChanged}
          />
        )
      )}
      <p>
        <button type="button" className="btn-text" onClick={() => void start({ type: "free" })}>
          Entrenar sin plan
        </button>
      </p>
      {sheet && <ExerciseLayer exerciseId={sheet} onClose={() => setSheet(undefined)} onOpenCredits={props.onOpenCredits} />}
    </main>
  );
}
