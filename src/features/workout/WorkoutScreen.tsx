import { useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { sessionName } from "../../shared/labels";
import { formatDuration } from "../../shared/units";
import { Autosave } from "./autosave";
import { ExerciseCard, type CardActions } from "./ExerciseCard";
import { RestTimerBar } from "./RestTimerBar";

type Confirm = { kind: "finish"; pending: number } | { kind: "cancel" };

function useNow(now: () => number) {
  const [t, setT] = useState(now());
  useEffect(() => {
    const id = setInterval(() => setT(now()), 1000);
    return () => clearInterval(id);
  }, [now]);
  return t;
}

export function WorkoutScreen(props: {
  initial: WorkoutView;
  now?: () => number;
  autosave?: Autosave;
  onClosed: (sessionId: number) => void;
  onGuided?: () => void;
}) {
  const now = props.now ?? Date.now;
  const [autosave] = useState(() => props.autosave ?? new Autosave());
  const [view, setView] = useState(props.initial);
  const [exercises, setExercises] = useState<Exercise[]>([]);
  const [error, setError] = useState<string>();
  const [confirm, setConfirm] = useState<Confirm>();
  const [adding, setAdding] = useState(false);
  const [query, setQuery] = useState("");
  const [note, setNote] = useState(props.initial.session.note ?? "");
  const dragged = useRef<number | null>(null);
  const t = useNow(now);
  const s = view.session;

  useEffect(() => {
    api.getExerciseLibrary().then(
      (lib) => setExercises(lib.exercises),
      () => setExercises([]),
    );
    return () => void autosave.flush();
  }, [autosave]);

  const byId = useMemo(() => new Map(exercises.map((e) => [e.id, e])), [exercises]);
  const visible = useMemo(
    () => exercises.filter((e) => !e.deprecated && !e.archived).sort((a, b) => a.name.es.localeCompare(b.name.es, "es")),
    [exercises],
  );

  /** Runs a command that returns the view; returns the error message, if any. */
  const run = async (op: () => Promise<WorkoutView>): Promise<string | undefined> => {
    try {
      setView(await op());
      setError(undefined);
      return undefined;
    } catch (e) {
      const msg = errorMessage(e);
      return msg;
    }
  };
  const runShown = (op: () => Promise<WorkoutView>) => {
    void run(op).then((m) => m && setError(m));
  };

  const order = s.exercises.map((e) => e.id);
  const reorder = (from: number, to: number) => {
    if (from === to || to < 0 || to >= order.length) return;
    const next = [...order];
    const [moved] = next.splice(from, 1);
    if (moved === undefined) return;
    next.splice(to, 0, moved);
    runShown(() => api.reorderWorkoutExercises(next));
  };

  const actionsFor = (index: number, id: number): CardActions => ({
    autosave,
    saveSet: (setId, input) => run(() => api.saveWorkoutSet(setId, input)),
    completeSet: (setId, input) => run(() => api.completeWorkoutSet(setId, input)),
    deleteSet: (setId) => {
      autosave.cancel(`set-${setId}`);
      runShown(() => api.deleteWorkoutSet(setId));
    },
    addSet: () => runShown(() => api.addWorkoutSet(id)),
    skip: (skipped) => runShown(() => api.skipWorkoutExercise(id, skipped)),
    substitute: (exerciseId) => runShown(() => api.substituteWorkoutExercise(id, exerciseId)),
    move: (delta) => reorder(index, index + delta),
    decide: (decision, load, reps) => run(() => api.decideProgression(id, decision, load, view.unit, reps)),
  });

  const finish = async (confirmed: boolean) => {
    try {
      await autosave.flush();
      const r = await api.finishWorkout(confirmed);
      if (r.needs_confirmation) setConfirm({ kind: "finish", pending: r.pending_sets });
      else props.onClosed(r.session_id);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const cancel = async () => {
    try {
      await autosave.flush();
      props.onClosed(await api.cancelWorkout());
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const switchUnit = async () => {
    try {
      const settings = await api.getTrainingSettings();
      await api.saveTrainingSettings({ ...settings, weight_unit: view.unit === "kg" ? "lb" : "kg" });
      const v = await api.getActiveWorkout();
      if (v) setView(v);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const elapsed = Math.max(0, Math.floor((t - Date.parse(s.started_at)) / 1000));
  const timerName = view.rest_timer ? (s.exercises.find((e) => e.id === view.rest_timer?.workout_exercise_id)?.exercise_name ?? "") : "";
  const matches = query.trim()
    ? visible.filter((e) => e.name.es.toLowerCase().includes(query.trim().toLowerCase())).slice(0, 30)
    : visible.slice(0, 30);

  return (
    <main className="workout">
      <header className="plan-head">
        <div>
          <p className="eyebrow">Entrenamiento en curso{s.routine_version !== null ? ` · versión ${s.routine_version}` : ""}</p>
          <h1>{sessionName(s.title)}</h1>
          <p className="muted">
            {s.planned_duration_s ? `Duración prevista: ${Math.round(s.planned_duration_s / 60)} min · ` : ""}
            Tiempo: {formatDuration(elapsed)}
          </p>
        </div>
        <div className="calendar-toolbar">
          {props.onGuided && s.exercises.length > 0 && (
            <button type="button" className="btn btn-primary" onClick={props.onGuided}>
              Volver a la sesión guiada
            </button>
          )}
          <div className="segmented" role="group" aria-label="Unidad de peso">
            <button type="button" aria-pressed={view.unit === "kg"} onClick={() => view.unit !== "kg" && void switchUnit()}>
              kg
            </button>
            <button type="button" aria-pressed={view.unit === "lb"} onClick={() => view.unit !== "lb" && void switchUnit()}>
              lb
            </button>
          </div>
        </div>
      </header>

      <div className="workout-progress">
        <label htmlFor="workout-progress">
          Progreso: {view.completed_sets}/{view.planned_sets} series
        </label>
        <progress id="workout-progress" max={Math.max(1, view.planned_sets)} value={view.completed_sets} />
      </div>

      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {view.rest_timer && (
        <RestTimerBar
          key={view.rest_timer.set_id}
          timer={view.rest_timer}
          exerciseName={timerName}
          now={now}
          onAdjust={(steps) => runShown(() => api.controlRestTimer({ type: "adjust", steps }))}
          onSkip={() => runShown(() => api.controlRestTimer({ type: "skip" }))}
        />
      )}

      <ol className="workout-exercises">
        {s.exercises.map((e, i) => {
          const ex = byId.get(e.exercise_id);
          return (
            <ExerciseCard
              key={e.id}
              item={e}
              detail={view.details.find((d) => d.workout_exercise_id === e.id)}
              exercise={ex}
              original={e.replaced_exercise_id ? byId.get(e.replaced_exercise_id) : undefined}
              alternatives={visible.filter((x) => x.id !== e.exercise_id && (!ex || x.pattern === ex.pattern))}
              unit={view.unit}
              index={i}
              count={s.exercises.length}
              defaultOpen={i === s.exercises.findIndex((x) => x.status === "pending")}
              actions={actionsFor(i, e.id)}
              onDragStart={() => (dragged.current = i)}
              onDrop={() => {
                if (dragged.current !== null) reorder(dragged.current, i);
                dragged.current = null;
              }}
            />
          );
        })}
      </ol>
      {s.exercises.length === 0 && <p className="muted">Entrenamiento libre: añade el primer ejercicio.</p>}

      <section className="sheet" aria-label="Añadir ejercicio">
        {adding ? (
          <form
            className="inline-form"
            aria-label="Añadir ejercicio improvisado"
            onSubmit={(ev) => {
              ev.preventDefault();
              const id = new FormData(ev.currentTarget).get("exercise");
              if (typeof id === "string" && id) {
                setAdding(false);
                setQuery("");
                runShown(() => api.addWorkoutExercise(id));
              }
            }}
          >
            <label>
              Buscar
              <input value={query} onChange={(e) => setQuery(e.target.value)} />
            </label>
            <label>
              Ejercicio
              <select name="exercise" defaultValue="">
                <option value="">Elige…</option>
                {matches.map((x) => (
                  <option key={x.id} value={x.id}>
                    {x.name.es}
                  </option>
                ))}
              </select>
            </label>
            <button type="submit" className="btn">
              Añadir
            </button>
            <button type="button" className="btn btn-ghost" onClick={() => setAdding(false)}>
              Cancelar
            </button>
          </form>
        ) : (
          <button type="button" className="btn btn-ghost" onClick={() => setAdding(true)}>
            Añadir ejercicio improvisado
          </button>
        )}
        <label className="field">
          <span>Nota de la sesión</span>
          <textarea
            value={note}
            maxLength={500}
            rows={2}
            onChange={(e) => {
              const v = e.target.value;
              setNote(v);
              autosave.schedule("note", async () => {
                const failed = await run(() => api.setWorkoutNote(v.trim() ? v : null));
                if (failed) setError(failed);
              });
            }}
          />
        </label>
      </section>

      {confirm && (
        <div className="banner banner-warn confirm" role="alertdialog" aria-label={confirm.kind === "finish" ? "Confirmar finalizar" : "Confirmar cancelar"}>
          <p>
            {confirm.kind === "finish"
              ? `Quedan ${confirm.pending} series sin completar y se descartarán. ¿Finalizar igualmente?`
              : "¿Cancelar el entrenamiento? Las series completadas se guardan en el historial; las no completadas se descartan."}
          </p>
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" onClick={() => setConfirm(undefined)}>
              Seguir entrenando
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void (confirm.kind === "finish" ? finish(true) : cancel())}>
              {confirm.kind === "finish" ? "Finalizar" : "Cancelar sesión"}
            </button>
          </div>
        </div>
      )}

      <footer className="workout-footer">
        <button type="button" className="btn btn-ghost" onClick={() => setConfirm({ kind: "cancel" })}>
          Cancelar sesión
        </button>
        <button type="button" className="btn btn-primary btn-big" onClick={() => void finish(false)}>
          Finalizar entrenamiento
        </button>
      </footer>
    </main>
  );
}
