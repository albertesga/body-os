// Write a mark down: tap the exercise, adjust the numbers and save. It is about what has
// already been done, so it never suggests more than the best mark so far.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseMark } from "../../ipc/bindings/ExerciseMark";
import type { ExerciseMarks } from "../../ipc/bindings/ExerciseMarks";
import type { ExerciseProgress } from "../../ipc/bindings/ExerciseProgress";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { Dial } from "../../shared/Dial";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { bumped, formatNumber, incrementInUnit, parseNumber, toDisplay, toDisplayDown } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { zoneOf } from "../../shared/zones";
import { toUtcInstant } from "../assessment/labels";
import { ExercisePicker } from "../exercises/ExercisePicker";
import { EFFORT } from "../workout/labels";
import { markText, shortDay } from "./labels";

const NONE: string[] = [];

export function MarkLayer(props: {
  byId: ReadonlyMap<string, Exercise>;
  today: string;
  /** Exercise already known; without it, it is chosen first. */
  exerciseId?: string;
  /** Mark to correct; without it, a new one. */
  mark?: ExerciseMark;
  onSaved: (mark: ExerciseMark) => void;
  onClose: () => void;
}) {
  const [picked, setPicked] = useState(props.exerciseId);
  const exercise = picked === undefined ? undefined : props.byId.get(picked);
  const title = props.mark ? "Corregir marca" : "Apuntar marca";
  return (
    <Layer label={title} onClose={props.onClose}>
      {exercise ? (
        <MarkForm
          key={exercise.id}
          exercise={exercise}
          today={props.today}
          mark={props.mark}
          onSaved={props.onSaved}
          onOther={props.exerciseId === undefined ? () => setPicked(undefined) : undefined}
        />
      ) : (
        <div className="page mark-pick">
          <h1>¿De qué ejercicio es la marca?</h1>
          <PlanPicker byId={props.byId} onPick={(e) => setPicked(e.id)} />
        </div>
      )}
    </Layer>
  );
}

/** The gallery with the exercises of the routines first. */
function PlanPicker(props: { byId: ReadonlyMap<string, Exercise>; onPick: (e: Exercise) => void }) {
  const plan = useLoad(api.getPlan);
  const ids = plan.data?.routines.flatMap((r) => r.routine.current.items.map((i) => i.exercise_id)) ?? NONE;
  return <ExercisePicker byId={props.byId} first={{ title: "Los de tus rutinas", ids }} onPick={props.onPick} />;
}

function MarkForm(props: { exercise: Exercise; today: string; mark?: ExerciseMark; onSaved: (mark: ExerciseMark) => void; onOther?: () => void }) {
  const { exercise } = props;
  const known = useLoad(
    useCallback(
      () => Promise.all([api.getExerciseProgress(exercise.id, null), api.listExerciseMarks(exercise.id), api.getTrainingSettings()]),
      [exercise.id],
    ),
  );
  return (
    <div className="split mark-form" data-zone={zoneOf(exercise)}>
      <div className="stage mark-art">
        <ExerciseArt exercise={exercise} decorative />
      </div>
      <div className="split-info">
        <div>
          <h1>{exercise.name.es}</h1>
          {exercise.laterality === "unilateral" && <p className="muted">Apunta lo que haces con un solo lado.</p>}
        </div>
        {known.error && (
          <p className="banner banner-error" role="alert">
            {known.error}
          </p>
        )}
        {known.data && (
          <Values {...props} progress={known.data[0]} marks={known.data[1][0]} unit={known.data[2].weight_unit} />
        )}
        {props.onOther && (
          <button type="button" className="btn-text" onClick={props.onOther}>
            Elegir otro ejercicio
          </button>
        )}
      </div>
    </div>
  );
}

function Values(props: {
  exercise: Exercise;
  today: string;
  mark?: ExerciseMark;
  progress: ExerciseProgress;
  marks?: ExerciseMarks;
  unit: WeightUnit;
  onSaved: (mark: ExerciseMark) => void;
}) {
  const { mark, unit, marks } = props;
  const { kind } = props.progress;
  const timed = kind === "duration";
  const start = mark ?? marks?.best;
  // As it is when correcting; for a new one, rounded down so it is never more than the best.
  const startLoad = !start?.load_kg ? "" : formatNumber(mark ? toDisplay(start.load_kg, unit) : toDisplayDown(start.load_kg, unit));
  const [load, setLoad] = useState(startLoad);
  const [amount, setAmount] = useState(String((timed ? start?.duration_s : start?.reps) ?? ""));
  const [effort, setEffort] = useState(mark?.rir ?? null);
  const [day, setDay] = useState(mark?.performed_on ?? props.today);
  const [showLoad, setShowLoad] = useState(kind === "load" || load !== "");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const step = incrementInUnit(props.progress.increment_kg, unit);
  /** "4 o más" also covers a higher one. */
  const pressed = (value: number) => effort !== null && Math.min(effort, 4) === value;

  const save = async () => {
    const l = showLoad ? parseNumber(load) : null;
    const a = parseNumber(amount);
    if (l === undefined || a === undefined || (a !== null && !Number.isInteger(a))) return setError("Escribe un número válido.");
    if (!day) return setError("Elige la fecha.");
    // Not touched: the stored kilos go back, not what was rounded to show it.
    const same = l !== null && load === startLoad && start?.load_kg;
    setBusy(true);
    try {
      const saved = await api.saveExerciseMark(mark?.id ?? null, {
        exercise_id: props.exercise.id,
        performed_at: mark?.performed_on === day ? mark.performed_at : day === props.today ? new Date().toISOString().replace(/\.\d{3}Z$/, "Z") : toUtcInstant(day, "12:00"),
        performed_on: day,
        load: same || l,
        unit: same ? "kg" : unit,
        reps: timed ? null : a,
        duration_s: timed ? a : null,
        rir: timed ? null : effort,
      });
      props.onSaved(saved);
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  };

  return (
    <form
      className="mark-values"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {marks && !mark && (
        <p>
          Tu mejor marca: <strong>{markText(kind, marks.best, unit)}</strong>, {shortDay(marks.best.performed_at)}.
        </p>
      )}
      <div className="dials">
        {showLoad && (
          <Dial
            id="mark-load"
            label={kind === "load" ? unit : `${unit} añadidos`}
            value={load}
            placeholder="0"
            decimal
            less={`Quitar ${formatNumber(step)} ${unit}`}
            more={`Añadir ${formatNumber(step)} ${unit}`}
            onType={setLoad}
            onStep={(d) => setLoad(bumped(load, d * step))}
          />
        )}
        <Dial
          id="mark-amount"
          label={timed ? "segundos" : "repeticiones"}
          value={amount}
          placeholder="0"
          less={timed ? "Quitar 5 segundos" : "Quitar 1 repetición"}
          more={timed ? "Añadir 5 segundos" : "Añadir 1 repetición"}
          onType={setAmount}
          onStep={(d) => setAmount(bumped(amount, d * (timed ? 5 : 1)))}
        />
      </div>
      {!showLoad && (
        <button type="button" className="btn-text" onClick={() => setShowLoad(true)}>
          Lo hice con peso añadido
        </button>
      )}
      {!timed && (
        <fieldset className="choice">
          <legend>¿Cuántas más podrías haber hecho? (opcional)</legend>
          <div className="choice-row">
            {EFFORT.map(([label, value]) => (
              <button key={value} type="button" aria-pressed={pressed(value)} onClick={() => setEffort(pressed(value) ? null : value)}>
                {label}
              </button>
            ))}
          </div>
        </fieldset>
      )}
      <label className="mark-day">
        ¿Cuándo?
        <input type="date" value={day} max={props.today} onChange={(e) => setDay(e.target.value)} />
      </label>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <button type="submit" className="btn-go" disabled={busy}>
        Guardar marca
      </button>
      <p>Apunta lo que ya has hecho. No hace falta probar tu máximo: una serie de varias repeticiones también cuenta.</p>
    </form>
  );
}
