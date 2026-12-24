// Plan: the week on top, the guides and the sessions below. One screen for what used to be Calendar,
// Plan and Train.
import { useCallback, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { StartWorkout } from "../../ipc/bindings/StartWorkout";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { useLoad } from "../../shared/useLoad";
import { CalendarScreen } from "../calendar/CalendarScreen";
import { ExerciseLayer } from "../exercises/ExerciseLayer";
import { GuidesSection } from "../guides/GuidesSection";
import { RoutinesSection } from "./RoutinesSection";

export function PlanScreen(props: { today: string; onStarted: (w: WorkoutView) => void; onOpenWorkout: (id: number) => void; onOpenCredits: () => void }) {
  const library = useLoad(api.getExerciseLibrary);
  const catalog = useLoad(api.listMuscleRegions);
  const [error, setError] = useState<string>();
  const [sheet, setSheet] = useState<string>();
  /** The routines changed below: the week reads them again; and the other way round. */
  const [version, setVersion] = useState(0);
  const [routineVersion, setRoutineVersion] = useState(0);
  /** Grows each time a guide sends the user to the typical week: the calendar starts over there. */
  const [placing, setPlacing] = useState(0);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);

  const onChanged = useCallback(() => setVersion((v) => v + 1), []);
  const onWeekChanged = useCallback(() => setRoutineVersion((v) => v + 1), []);
  const onAdded = useCallback(() => {
    onChanged();
    onWeekChanged();
  }, [onChanged, onWeekChanged]);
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
        key={placing}
        openIn={placing ? "typical" : undefined}
        today={props.today}
        refreshKey={version}
        byId={byId}
        onChanged={onWeekChanged}
        onStartWorkout={(entry_id) => void start({ type: "calendar_entry", entry_id })}
        onOpenWorkout={props.onOpenWorkout}
      />
      <GuidesSection byId={byId} refreshKey={version} onOpenExercise={setSheet} onAdded={onAdded} onPlaceInWeek={() => setPlacing((n) => n + 1)} />
      {catalog.error ? (
        <p className="banner banner-error" role="alert">
          {catalog.error}
        </p>
      ) : (
        catalog.data && (
          <RoutinesSection
            catalog={catalog.data}
            refreshKey={routineVersion}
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
