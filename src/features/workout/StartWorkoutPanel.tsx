import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { RoutineSummary } from "../../ipc/bindings/RoutineSummary";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";

/** Starts a session from a routine (adds today's entry) or a free workout. */
export function StartWorkoutPanel(props: { today: string; onStarted: (v: WorkoutView) => void }) {
  const [routines, setRoutines] = useState<RoutineSummary[]>([]);
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.getPlan().then((p) => setRoutines(p.routines.map((r) => r.routine).filter((r) => !r.archived)), () => setRoutines([]));
  }, []);
  const start = async (input: Parameters<typeof api.startWorkout>[0]) => {
    try {
      props.onStarted(await api.startWorkout(input, props.today));
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <main className="workout">
      <header className="plan-head">
        <div>
          <p className="eyebrow">Entrenar</p>
          <h1>Empezar un entrenamiento</h1>
          <p className="muted">También puedes empezar una sesión pendiente desde el calendario.</p>
        </div>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <ul className="start-list">
        {routines.map((r) => (
          <li key={r.id}>
            <button type="button" className="btn btn-primary btn-big" onClick={() => void start({ type: "routine", routine_id: r.id })}>
              Empezar {r.current.name}
            </button>
            <span className="muted small">
              {" "}
              {r.current.items.length} ejercicios · {Math.round(r.current.target_duration_s / 60)} min
            </span>
          </li>
        ))}
        <li>
          <button type="button" className="btn btn-big" onClick={() => void start({ type: "free" })}>
            Entrenamiento libre
          </button>
        </li>
      </ul>
    </main>
  );
}
