// Guided workout: one exercise at a time on the whole screen, with its demonstration, the
// values already filled in and one button. The list view keeps every detail one tap away.
import { useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { SetInput } from "../../ipc/bindings/SetInput";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { Layer } from "../../shared/Layer";
import { sessionName } from "../../shared/labels";
import { formatDuration, formatNumber, incrementInUnit, parseNumber, toDisplay } from "../../shared/units";
import { zoneOf, type Zone } from "../../shared/zones";
import { ExerciseLayer } from "../exercises/ExerciseLayer";
import { ExerciseStage } from "../exercises/ExerciseStage";
import { Autosave } from "./autosave";
import { completedSets, goalText, isTimed, pendingSet, position, startValues, type Position } from "./guided";
import { PAIN_ADVICE } from "./labels";
import { remainingS } from "./RestTimerBar";
import { SessionClosed, SessionReview } from "./SessionReview";
import { SwapPicker } from "./SwapPicker";
import { WorkoutScreen } from "./WorkoutScreen";

const EFFORT: [string, number][] = [["0", 0], ["1", 1], ["2", 2], ["3", 3], ["4 o más", 4]];

type Mode = "guided" | "list";

export function GuidedWorkout(props: { initial: WorkoutView; now?: () => number; onExit: () => void; onOpenCredits?: () => void }) {
  const now = props.now ?? Date.now;
  const [view, setView] = useState(props.initial);
  const [mode, setMode] = useState<Mode>(props.initial.session.exercises.length === 0 ? "list" : "guided");
  const [exercises, setExercises] = useState<Exercise[]>([]);
  const [jump, setJump] = useState<number>();
  const [closed, setClosed] = useState<WorkoutView>();
  const [sheet, setSheet] = useState<string>();
  const [swapping, setSwapping] = useState(false);
  const [error, setError] = useState<string>();
  const [t, setT] = useState(now);
  const [autosave] = useState(() => new Autosave());

  useEffect(() => {
    api.getExerciseLibrary().then((l) => setExercises(l.exercises), () => setExercises([]));
  }, []);
  useEffect(() => () => void autosave.flush(), [autosave]);
  useEffect(() => {
    const id = setInterval(() => setT(now()), 1000);
    return () => clearInterval(id);
  }, [now]);

  const byId = useMemo(() => new Map(exercises.map((e) => [e.id, e])), [exercises]);
  const zoneFor = (e: WorkoutExercise): Zone | undefined => {
    const x = byId.get(e.exercise_id);
    return x && zoneOf(x);
  };

  /** Runs a command that returns the session; returns whether it worked. */
  const run = async (op: () => Promise<WorkoutView>): Promise<boolean> => {
    try {
      setView(await op());
      setError(undefined);
      setT(now());
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    }
  };
  /** Nothing typed is lost: what is waiting is saved before leaving. */
  const exit = async () => {
    await autosave.flush();
    props.onExit();
  };
  const backToGuided = async () => {
    await autosave.flush();
    const w = await api.getActiveWorkout().catch(() => null);
    if (w) setView(w);
    setMode("guided");
  };
  const discard = async () => {
    try {
      await api.cancelWorkout();
      props.onExit();
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const onClosed = async (id: number) => {
    try {
      const w = await api.getWorkout(id);
      if (w.session.status === "completed") return setClosed(w);
    } catch {
      // The session is already saved: without its summary, go back to today.
    }
    props.onExit();
  };
  const finish = async () => {
    try {
      const r = await api.finishWorkout(true);
      await onClosed(r.session_id);
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  if (closed) return <SessionClosed view={closed} byId={byId} onExit={props.onExit} />;
  const title = sessionName(view.session.title);
  if (mode === "list")
    return (
      <Layer label={`${title}: lista completa`} closeLabel="Salir y seguir más tarde" onClose={() => void exit()}>
        <WorkoutScreen initial={view} now={props.now} autosave={autosave} onClosed={(id) => void onClosed(id)} onGuided={() => void backToGuided()} />
      </Layer>
    );

  const at = position(view, jump);
  const errorNote = error && (
    <p className="banner banner-error" role="alert">
      {error}
    </p>
  );
  if (!at)
    return (
      <Layer label={title} closeLabel="Salir y seguir más tarde" onClose={() => void exit()}>
        <SessionReview
          view={view}
          byId={byId}
          elapsedS={Math.max(0, Math.floor((t - Date.parse(view.session.started_at)) / 1000))}
          onDecide={(id, decision, load, reps) => run(() => api.decideProgression(id, decision, load, view.unit, reps))}
          onList={() => setMode("list")}
          onFinish={() => void finish()}
          onDiscard={() => void discard()}
        />
        {errorNote}
      </Layer>
    );

  const timer = view.rest_timer;
  const left = timer ? remainingS(timer, t) : 0;
  if (timer && left > 0)
    return (
      <Layer label="Descanso" closeLabel="Salir y seguir más tarde" onClose={() => void exit()} className="guided">
        <section className="guided-full" data-zone={zoneFor(at.exercise)} aria-label="Descanso">
          <p>Descansa</p>
          <p className="rest-clock" role="timer">
            {formatDuration(left)}
          </p>
          <p>
            Después: {at.exercise.exercise_name}, serie {setNumber(at)} de {at.exercise.sets.length}
          </p>
          <div className="row">
            <button type="button" className="btn btn-on btn-xl" onClick={() => void run(() => api.controlRestTimer({ type: "skip" }))}>
              Seguir ya
            </button>
            <button type="button" className="btn btn-outline" aria-label="Restar 15 segundos" onClick={() => void run(() => api.controlRestTimer({ type: "adjust", steps: -1 }))}>
              −15 s
            </button>
            <button type="button" className="btn btn-outline" aria-label="Sumar 15 segundos" onClick={() => void run(() => api.controlRestTimer({ type: "adjust", steps: 1 }))}>
              +15 s
            </button>
          </div>
          <button type="button" className="btn-text" onClick={() => setMode("list")}>
            Corregir la serie anterior
          </button>
          {errorNote}
        </section>
      </Layer>
    );

  const exercise = byId.get(at.exercise.exercise_id);
  return (
    <Layer label={`${title}: ${at.exercise.exercise_name}`} closeLabel="Salir y seguir más tarde" onClose={() => void exit()} className="guided">
      <nav className="guided-top" aria-label="Ejercicios de la sesión">
        {view.session.exercises.map((e, i) => {
          const done = completedSets(e).length;
          return (
            <button
              key={e.id}
              type="button"
              data-zone={zoneFor(e)}
              aria-current={e.id === at.exercise.id ? "step" : undefined}
              aria-label={`${i + 1}. ${e.exercise_name}: ${e.status === "skipped" ? "saltado" : `${done} de ${e.sets.length} series`}`}
              disabled={!pendingSet(e)}
              onClick={() => setJump(e.id)}
            >
              <span>
                <i style={{ width: `${e.status === "skipped" ? 0 : (done / Math.max(1, e.sets.length)) * 100}%` }} />
              </span>
            </button>
          );
        })}
      </nav>
      <div className="split" data-zone={zoneFor(at.exercise)}>
        {exercise ? <ExerciseStage key={exercise.id} exercise={exercise} /> : <div className="stage" />}
        <SetPanel
          key={at.set.id}
          at={at}
          view={view}
          error={error}
          restOver={!!timer && left === 0}
          autosave={autosave}
          onSave={(input) => run(() => api.saveWorkoutSet(at.set.id, input))}
          onComplete={(input) => run(() => api.completeWorkoutSet(at.set.id, input))}
          onSkip={async (pain) => {
            // Rust keeps the pain with the sets already done; the note says it in words, also
            // when the exercise ends without any.
            if (pain !== null) {
              const line = `Dolor ${pain}/10 en ${at.exercise.exercise_name}.`;
              const note = [view.session.note, line].filter(Boolean).join(" ");
              if (note.length <= 500 && !(await run(() => api.setWorkoutNote(note)))) return;
            }
            await run(() => api.skipWorkoutExercise(at.exercise.id, true));
          }}
          onHow={exercise ? () => setSheet(exercise.id) : undefined}
          onSwap={() => setSwapping(true)}
          onList={() => setMode("list")}
        />
      </div>
      {sheet && <ExerciseLayer exerciseId={sheet} closeLabel="Volver a la sesión" onClose={() => setSheet(undefined)} onOpenCredits={props.onOpenCredits} />}
      {swapping && (
        <SwapPicker
          current={at.exercise}
          exercises={exercises}
          onClose={() => setSwapping(false)}
          onPick={async (id) => {
            if (await run(() => api.substituteWorkoutExercise(at.exercise.id, id))) setSwapping(false);
          }}
        />
      )}
    </Layer>
  );
}

type Dials = { load: string; amount: string; effort: number | null };

const setNumber = (at: Position) => at.exercise.sets.indexOf(at.set) + 1;

function SetPanel(props: {
  at: Position;
  view: WorkoutView;
  error?: string;
  restOver: boolean;
  autosave: Autosave;
  onSave: (input: SetInput) => Promise<boolean>;
  onComplete: (input: SetInput) => Promise<boolean>;
  onSkip: (pain: number | null) => Promise<void>;
  onHow?: () => void;
  onSwap: () => void;
  onList: () => void;
}) {
  const { exercise, set } = props.at;
  const unit: WeightUnit = props.view.unit;
  const detail = props.view.details.find((d) => d.workout_exercise_id === exercise.id);
  const external = detail?.external_load ?? true;
  const timed = isTimed(exercise.planned);
  const [initial] = useState(() => startValues(exercise, set));
  const [dials, setDials] = useState<Dials>({
    load: initial.load_kg === null ? "" : formatNumber(toDisplay(initial.load_kg, unit)),
    amount: String((timed ? initial.duration_s : initial.reps) ?? ""),
    effort: set.values.rir,
  });
  const { load, amount, effort } = dials;
  const [pain, setPain] = useState<number | null>(set.values.pain);
  const [askPain, setAskPain] = useState(false);
  const [showLoad, setShowLoad] = useState(external || (initial.load_kg ?? 0) > 0);
  const saveKey = `set-${set.id}`;
  const started = completedSets(exercise).length > 0;
  const [invalid, setInvalid] = useState<string>();
  const [busy, setBusy] = useState(false);
  const step = incrementInUnit(detail?.increment_kg ?? 2.5, unit);
  /** "4 o más" also covers a higher RIR written in the list. */
  const pressed = (value: number) => effort !== null && Math.min(effort, 4) === value;
  const noLoad = external && load.trim() === "";

  /** The values as typed, or undefined when they are not numbers. */
  const read = (d: Dials, painValue: number | null): SetInput | undefined => {
    const l = showLoad ? parseNumber(d.load) : null;
    const a = parseNumber(d.amount);
    if (l === undefined || a === undefined || (a !== null && !Number.isInteger(a))) return undefined;
    return {
      load: l,
      unit,
      reps: timed ? set.values.reps : a,
      duration_s: timed ? a : set.values.duration_s,
      rir: d.effort,
      rpe: set.values.rpe,
      rest_s: set.values.rest_s,
      pain: painValue,
      note: set.values.note,
      is_warmup: set.values.is_warmup,
    };
  };
  /** Changes a dial and saves it shortly after, like the list does. */
  const change = (patch: Partial<Dials>) => {
    const next = { ...dials, ...patch };
    setDials(next);
    setInvalid(undefined);
    const i = read(next, pain);
    if (i) props.autosave.schedule(saveKey, () => props.onSave(i));
    else props.autosave.cancel(saveKey);
  };
  /** Sends the values now; says so when they are not numbers. */
  const send = (painValue: number | null, op: (i: SetInput) => Promise<unknown>) => {
    const i = read(dials, painValue);
    setInvalid(i ? undefined : "Introduce un número válido.");
    if (!i) return;
    void busyWhile(async () => {
      await props.autosave.settle(saveKey);
      await op(i);
    });
  };
  const busyWhile = async (op: () => Promise<unknown>) => {
    setBusy(true);
    await op();
    setBusy(false);
  };
  const bump = (text: string, delta: number) => formatNumber(Math.max(0, Math.round(((parseNumber(text) ?? 0) + delta) * 100) / 100));

  const problem = (invalid ?? props.error) && (
    <p className="banner banner-error" role="alert">
      {invalid ?? props.error}
    </p>
  );

  return (
    <div className="split-info">
      <div>
        {props.restOver && <p role="status">Descanso terminado</p>}
        <h1>{exercise.exercise_name}</h1>
        <p className="guided-goal">
          Serie {setNumber(props.at)} de {exercise.sets.length}. {goalText(exercise.planned)}
        </p>
      </div>

      {askPain ? (
        <section className="pain" aria-label="Me duele">
          <fieldset className="choice">
            <legend>¿Cuánto te duele, de 1 a 10?</legend>
            <div className="choice-row">
              {Array.from({ length: 10 }, (_, i) => i + 1).map((n) => (
                <button
                  key={n}
                  type="button"
                  aria-pressed={pain === n}
                  disabled={busy}
                  onClick={() => send(n, async (i) => (await props.onSave(i)) && setPain(n))}
                >
                  {n}
                </button>
              ))}
            </div>
          </fieldset>
          <p className="banner banner-warn" role="note">
            {PAIN_ADVICE}
          </p>
          {problem}
          {!pain && <p className="muted small">Elige un número: así queda apuntado y no te propondremos subir en este ejercicio.</p>}
          <div className="row">
            <button type="button" className="btn btn-primary" disabled={busy || !pain} onClick={() => void busyWhile(() => props.onSkip(pain))}>
              Saltar este ejercicio
            </button>
            <button type="button" className="btn-text" onClick={() => setAskPain(false)}>
              Volver a la serie
            </button>
          </div>
        </section>
      ) : (
        <>
          <div className="dials">
            {showLoad && (
              <div className="dial">
                <label htmlFor="guided-load">{external ? unit : `${unit} de lastre`}</label>
                <input id="guided-load" inputMode="decimal" value={load} placeholder="¿?" onChange={(e) => change({ load: e.target.value })} />
                <div className="dial-steps">
                  <button type="button" aria-label={`Quitar ${formatNumber(step)} ${unit}`} onClick={() => change({ load: bump(load, -step) })}>
                    −
                  </button>
                  <button type="button" aria-label={`Añadir ${formatNumber(step)} ${unit}`} onClick={() => change({ load: bump(load, step) })}>
                    +
                  </button>
                </div>
              </div>
            )}
            <div className="dial">
              <label htmlFor="guided-amount">{timed ? "segundos" : "repeticiones"}</label>
              <input id="guided-amount" inputMode="numeric" value={amount} onChange={(e) => change({ amount: e.target.value })} />
              <div className="dial-steps">
                <button type="button" aria-label={timed ? "Quitar 5 segundos" : "Quitar 1 repetición"} onClick={() => change({ amount: bump(amount, timed ? -5 : -1) })}>
                  −
                </button>
                <button type="button" aria-label={timed ? "Añadir 5 segundos" : "Añadir 1 repetición"} onClick={() => change({ amount: bump(amount, timed ? 5 : 1) })}>
                  +
                </button>
              </div>
            </div>
          </div>
          {noLoad && <p className="muted">Es tu primera vez con este ejercicio: elige un peso que controles y apúntalo.</p>}
          {!timed && (
            <fieldset className="choice">
              <legend>¿Cuántas más podrías haber hecho? (opcional)</legend>
              <div className="choice-row">
                {EFFORT.map(([label, value]) => (
                  <button key={value} type="button" aria-pressed={pressed(value)} onClick={() => change({ effort: pressed(value) ? null : value })}>
                    {label}
                  </button>
                ))}
              </div>
            </fieldset>
          )}
          {problem}
          <button
            type="button"
            className="btn-go"
            disabled={busy || noLoad}
            onClick={() => send(pain, props.onComplete)}
          >
            Serie hecha
          </button>
          <div className="guided-exits">
            {props.onHow && (
              <button type="button" className="btn-text" onClick={props.onHow}>
                Cómo se hace
              </button>
            )}
            <button
              type="button"
              className="btn-text"
              disabled={started}
              title={started ? "Ya has hecho una serie. Salta este ejercicio y añade otro desde la lista." : undefined}
              onClick={props.onSwap}
            >
              Cambiar ejercicio
            </button>
            <button type="button" className="btn-text" onClick={() => setAskPain(true)}>
              Me duele
            </button>
            <button type="button" className="btn-text" disabled={busy} onClick={() => void busyWhile(() => props.onSkip(null))}>
              Saltar
            </button>
            {!showLoad && (
              <button type="button" className="btn-text" onClick={() => setShowLoad(true)}>
                Añadir lastre
              </button>
            )}
            <button type="button" className="btn-text" onClick={props.onList}>
              Ver lista
            </button>
          </div>
        </>
      )}
    </div>
  );
}
