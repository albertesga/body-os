// End of the guided workout: what was done, the best marks of the session (computed in
// Rust) and what to try next time. Nothing is decided for the user.
import type { DecisionKind } from "../../ipc/bindings/DecisionKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Layer } from "../../shared/Layer";
import { sessionName } from "../../shared/labels";
import { LoadedBar } from "../../shared/LoadedBar";
import { toDisplay } from "../../shared/units";
import { zoneOf } from "../../shared/zones";
import { completedSets } from "./guided";
import { deltaText, markText, OPTIONAL_PROGRESS, PAIN_ADVICE, recommendationReason, recommendationTarget, setsText, WITHOUT_RIR_NOTE } from "./labels";

type ById = ReadonlyMap<string, Exercise>;
type Decide = (workoutExerciseId: number, decision: DecisionKind, load: number | null, reps: number[]) => Promise<boolean>;

const minutes = (s: number) => {
  const m = Math.max(1, Math.round(s / 60));
  return `${m} ${m === 1 ? "minuto" : "minutos"}`;
};
/** A session left open for hours says nothing about how long it took: no time then. */
const LEFT_OPEN_S = 6 * 3600;
const setsAndTime = (sets: number, s: number | null) => `${setsCount(sets)}${s !== null && s > 0 && s <= LEFT_OPEN_S ? ` en ${minutes(s)}` : ""}`;
const setsCount = (n: number) => `${n} ${n === 1 ? "serie" : "series"}`;
const painOf = (e: WorkoutExercise) => Math.max(0, ...e.sets.map((x) => x.values.pain ?? 0));
/** The pain of an exercise without sets goes to the note when the session closes (Rust). */
const skippedText = (e: WorkoutExercise) => {
  const pain = painOf(e);
  return pain > 0 ? `${e.exercise_name} (dolor ${pain}/10)` : e.exercise_name;
};
const doneExercises = (view: WorkoutView) => view.session.exercises.filter((e) => completedSets(e).length > 0);

const zoneIn = (byId: ById, e: WorkoutExercise) => {
  const x = byId.get(e.exercise_id);
  return x ? zoneOf(x) : "push";
};

/** The loaded bar of the session: one plate per exercise done. */
function DoneBar(props: { done: WorkoutExercise[]; byId: ById }) {
  const n = props.done.length;
  return (
    <div className="closed-bar">
      <LoadedBar label={`${n} ${n === 1 ? "ejercicio hecho" : "ejercicios hechos"}`} plates={props.done.map((e) => ({ zone: zoneIn(props.byId, e), done: true }))} />
    </div>
  );
}

function DoneItem(props: { item: WorkoutExercise; view: WorkoutView; byId: ById; onDecide?: Decide }) {
  const { item, view } = props;
  const e = props.byId.get(item.exercise_id);
  const s = view.details.find((d) => d.workout_exercise_id === item.id)?.summary;
  const done = completedSets(item).map((x) => x.values);
  const delta = s && deltaText(s, view.unit);
  const best = s && s.delta !== null && s.delta > 0;
  const r = s?.recommendation;
  return (
    <li className="done-item">
      <span className="thumb" data-zone={e && zoneOf(e)}>
        <ExerciseArt exercise={e ?? { name: { es: item.exercise_name, en: item.exercise_name } }} decorative />
      </span>
      <div>
        <h3>{item.exercise_name}</h3>
        <p>{setsText(done, view.unit)}</p>
        {s?.current && (
          <p className="muted">
            {markText(s.current, view.unit)}
            {s.current.kind === "e1rm" && s.current.without_rir && ` (${WITHOUT_RIR_NOTE})`}
            {best ? `. Tu mejor marca: ${delta} respecto a la anterior` : delta && s.delta !== 0 ? `. ${delta} respecto a tu mejor marca` : ""}
          </p>
        )}
        {s?.pain_reported && <p className="muted">{PAIN_ADVICE}</p>}
        {r && props.onDecide && (
          <p>
            <strong>La próxima vez: {recommendationTarget(r, view.unit)}.</strong> {recommendationReason(r, done, item.planned, view.unit)}
          </p>
        )}
      </div>
      {r && props.onDecide && (
        <div className="row">
          {item.decision ? (
            <span role="status">{item.decision.decision === "accepted" ? "Apuntado" : "Sin cambios"}</span>
          ) : (
            <>
              <button
                type="button"
                className="btn btn-primary"
                aria-label={`Apuntar el objetivo de ${item.exercise_name}`}
                onClick={() => void props.onDecide?.(item.id, "accepted", r.load_kg === null ? null : toDisplay(r.load_kg, view.unit), r.reps_target)}
              >
                Apuntar
              </button>
              <button type="button" className="btn btn-ghost" aria-label={`No cambiar ${item.exercise_name}`} onClick={() => void props.onDecide?.(item.id, "rejected", null, [])}>
                No
              </button>
            </>
          )}
        </div>
      )}
    </li>
  );
}

export function SessionReview(props: { view: WorkoutView; byId: ById; elapsedS: number; onDecide: Decide; onList: () => void; onFinish: () => void; onDiscard: () => void }) {
  const { view } = props;
  const done = doneExercises(view);
  const skipped = view.session.exercises.filter((e) => e.status === "skipped");
  if (done.length === 0)
    return (
      <main className="done">
        <h1>No has hecho ninguna serie</h1>
        <p className="lead">Has saltado todos los ejercicios. Puedes retomar alguno o salir: la sesión seguirá pendiente.</p>
        <div className="row">
          <button type="button" className="btn btn-primary btn-xl" onClick={props.onList}>
            Ver la lista
          </button>
          <button type="button" className="btn-text" onClick={props.onDiscard}>
            Salir sin entrenar
          </button>
        </div>
      </main>
    );
  const offers = view.details.some((d) => d.summary?.recommendation);
  return (
    <main className="done">
      <h1>Última serie, hecha</h1>
      <p className="lead">
        {setsAndTime(view.completed_sets, Math.max(1, props.elapsedS))}.
      </p>
      <DoneBar done={done} byId={props.byId} />
      <ul className="done-list" aria-label="Ejercicios hechos">
        {done.map((e) => (
          <DoneItem key={e.id} item={e} view={view} byId={props.byId} onDecide={props.onDecide} />
        ))}
      </ul>
      {offers && <p className="muted small">{OPTIONAL_PROGRESS}</p>}
      {skipped.length > 0 && (
        <p className="muted">
          Saltados: {skipped.map(skippedText).join(", ")}.{skipped.some((e) => painOf(e) > 0) && ` ${PAIN_ADVICE}`}
        </p>
      )}
      <div className="row">
        <button type="button" className="btn btn-primary btn-xl" onClick={props.onFinish}>
          Guardar y terminar
        </button>
        <button type="button" className="btn-text" onClick={props.onList}>
          Ver lista y corregir
        </button>
      </div>
    </main>
  );
}

export function SessionClosed(props: { view: WorkoutView; byId: ById; onExit: () => void }) {
  const { view } = props;
  const done = doneExercises(view);
  const best = done.filter((e) => (view.details.find((d) => d.workout_exercise_id === e.id)?.summary?.delta ?? 0) > 0);
  const title = `${sessionName(view.session.title)}, hecha`;
  return (
    <Layer label={title} closeLabel="Volver a Hoy" onClose={props.onExit} className="guided">
      <section className="guided-full" data-zone={done[0] && zoneIn(props.byId, done[0])}>
        <h1>{title}</h1>
        <DoneBar done={done} byId={props.byId} />
        <p>
          {setsAndTime(view.completed_sets, view.session.duration_s)}.
          {best.length > 0 && ` Mejor marca en ${best.map((e) => e.exercise_name.toLowerCase()).join(" y ")}.`}
        </p>
        <button type="button" className="btn btn-on btn-xl" onClick={props.onExit}>
          Volver a Hoy
        </button>
      </section>
    </Layer>
  );
}
