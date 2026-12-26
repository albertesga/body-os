import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseProgress } from "../../ipc/bindings/ExerciseProgress";
import type { HistoryPage } from "../../ipc/bindings/HistoryPage";
import type { PeriodComparison } from "../../ipc/bindings/PeriodComparison";
import type { PeriodStats } from "../../ipc/bindings/PeriodStats";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutSession } from "../../ipc/bindings/WorkoutSession";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { addDays, todayIso } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import { sessionName } from "../../shared/labels";
import { formatDelta, formatDuration, formatLoad, toDisplay } from "../../shared/units";
import { useLatest } from "../../shared/useLatest";
import { zoneOf } from "../../shared/zones";
import { ExerciseCard } from "../workout/ExerciseCard";
import { E1RM_EXCLUSION_LABELS, ESTIMATE_NOTE, localDateTime, localDayStartUtc, PAIN_ADVICE, SAME_EXERCISE_NOTE, setsText, WITHOUT_RIR_NOTE, WORKOUT_STATUS_LABELS } from "../workout/labels";
import { ProgressChart } from "./ProgressChart";
import { RecordEditor } from "./RecordEditor";
import { byName, WorkoutTile } from "./WorkoutTile";
import { EmptyState } from "../../app/EmptyState";

const PAGE = 20;

function editedText(utc: string): string {
  return `Editado el ${new Date(utc).toLocaleDateString("es-ES", { day: "numeric", month: "short", year: "numeric" })}`;
}

/** Pain logged in a set, or in the note: the one of an exercise without sets ends there (Rust). */
const hasPain = (s: WorkoutSession) => /\bdolor \d/i.test(s.note ?? "") || s.exercises.some((e) => e.sets.some((x) => (x.values.pain ?? 0) > 0));

function WorkoutDetail(props: { view: WorkoutView; exercises: Map<string, Exercise>; onBack: () => void; onChanged: (v: WorkoutView) => void; onDeleted: () => void }) {
  const { session: s, unit } = props.view;
  const [editing, setEditing] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [error, setError] = useState<string>();
  const sets = s.exercises.reduce((n, e) => n + e.sets.length, 0);
  const withSets = s.exercises.filter((e) => e.sets.length > 0).length;
  const remove = async () => {
    try {
      await api.deleteWorkoutRecord(s.id);
      props.onDeleted();
    } catch (e) {
      setError(errorMessage(e));
      setConfirmDelete(false);
    }
  };
  return (
    <section className="sheet" aria-label="Detalle del entrenamiento">
      <button type="button" className="as-link" onClick={props.onBack}>
        ← Volver al historial
      </button>
      <div className="detail-head">
        <h2>
          {sessionName(s.title)}
        </h2>
        {!editing && (
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" onClick={() => setEditing(true)}>
              Editar
            </button>
            <button type="button" className="btn btn-ghost btn-danger" onClick={() => setConfirmDelete(true)}>
              Eliminar
            </button>
          </div>
        )}
      </div>
      <p className="muted">
        {localDateTime(s.started_at)} · {WORKOUT_STATUS_LABELS[s.status]}
        {s.duration_s ? ` · ${formatDuration(s.duration_s)}` : ""}
        {s.edited_at ? ` · ${editedText(s.edited_at)}` : ""}
        {s.routine_version !== null ? ` · versión ${s.routine_version} de la rutina` : " · entrenamiento libre"}
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {confirmDelete && (
        <div className="banner banner-warn confirm" role="alertdialog" aria-label="Confirmar eliminar">
          <p>
            ¿Eliminar el entrenamiento del {localDateTime(s.started_at)}? Se borrarán {sets} {sets === 1 ? "serie" : "series"} de {withSets}{" "}
            {withSets === 1 ? "ejercicio" : "ejercicios"}. Los informes ya generados no cambian. Esta acción no se puede deshacer.
          </p>
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" onClick={() => setConfirmDelete(false)}>
              Cancelar
            </button>
            <button type="button" className="btn btn-primary btn-danger" onClick={() => void remove()}>
              Eliminar entrenamiento
            </button>
          </div>
        </div>
      )}
      {editing ? (
        <RecordEditor
          view={props.view}
          onCancel={() => setEditing(false)}
          onSaved={(v) => {
            setEditing(false);
            props.onChanged(v);
          }}
        />
      ) : (
        <>
          {s.note && <p>{s.note}</p>}
          {hasPain(s) && <p role="note">{PAIN_ADVICE}</p>}
          <ul className="logged-list">
            {s.exercises.map((e) => {
              const exercise = props.exercises.get(e.exercise_id);
              const done = setsText(e.sets.filter((x) => x.completed_at !== null).map((x) => x.values), unit);
              return (
                <li key={e.id} data-zone={exercise ? zoneOf(exercise) : undefined}>
                  <ExerciseArt exercise={exercise ?? { name: { es: e.exercise_name, en: e.exercise_name } }} decorative />
                  <span>
                    <strong>{e.exercise_name}</strong>
                    <span className="logged-sets">{done || (e.status === "skipped" ? "Saltado" : "Sin series")}</span>
                  </span>
                </li>
              );
            })}
          </ul>
          <Fold summary="Todos los datos">
            <p className="muted small">Cambiar la rutina después no modifica este registro. Si algo está mal, pulsa «Editar».</p>
            <ol className="workout-exercises">
              {s.exercises.map((e, i) => (
                <ExerciseCard
                  key={e.id}
                  item={e}
                  detail={props.view.details.find((d) => d.workout_exercise_id === e.id)}
                  exercise={props.exercises.get(e.exercise_id)}
                  original={e.replaced_exercise_id ? props.exercises.get(e.replaced_exercise_id) : undefined}
                  alternatives={[]}
                  unit={unit}
                  index={i}
                  count={s.exercises.length}
                  readOnly
                  defaultOpen
                />
              ))}
            </ol>
          </Fold>
        </>
      )}
    </section>
  );
}

function StatsTable(props: { a: PeriodStats; b: PeriodStats; unit: WeightUnit; external: boolean }) {
  const { a, b, unit } = props;
  const load = (v: number | null) => (v === null ? "—" : `≈ ${formatLoad(v, unit)}`);
  const reps = [...new Set([...a.best_load_by_reps, ...b.best_load_by_reps].map((x) => x.reps))].sort((x, y) => x - y);
  const at = (s: PeriodStats, r: number) => {
    const v = s.best_load_by_reps.find((x) => x.reps === r);
    return v ? formatLoad(v.load_kg, unit) : "—";
  };
  return (
    <table className="volume-table">
      <thead>
        <tr>
          <th scope="col">Métrica</th>
          <th scope="col">Periodo 1</th>
          <th scope="col">Periodo 2</th>
        </tr>
      </thead>
      <tbody>
        <tr>
          <th scope="row">Sesiones</th>
          <td>{a.sessions}</td>
          <td>{b.sessions}</td>
        </tr>
        {props.external && (
          <tr>
            <th scope="row">Mejor 1RM estimado</th>
            <td>{load(a.best_e1rm_kg)}</td>
            <td>{load(b.best_e1rm_kg)}</td>
          </tr>
        )}
        {props.external &&
          reps.map((r) => (
            <tr key={r}>
              <th scope="row">Mejor carga a {r} reps</th>
              <td>{at(a, r)}</td>
              <td>{at(b, r)}</td>
            </tr>
          ))}
        <tr>
          <th scope="row">Máx. repeticiones en una serie</th>
          <td>{a.max_reps ?? "—"}</td>
          <td>{b.max_reps ?? "—"}</td>
        </tr>
        <tr>
          <th scope="row">Repeticiones totales</th>
          <td>{a.total_reps}</td>
          <td>{b.total_reps}</td>
        </tr>
        {props.external && (
          <tr>
            <th scope="row">Tonelaje (carga × reps)</th>
            <td>{formatLoad(a.tonnage_kg, unit)}</td>
            <td>{formatLoad(b.tonnage_kg, unit)}</td>
          </tr>
        )}
      </tbody>
    </table>
  );
}

function ProgressPanel(props: { exercises: Exercise[]; unit: WeightUnit; initialExercise?: string; today: string }) {
  const [exerciseId, setExerciseId] = useState(props.initialExercise ?? "");
  const [progress, setProgress] = useState<ExerciseProgress>();
  const [cmp, setCmp] = useState<PeriodComparison>();
  const [error, setError] = useState<string>();
  // Default: the last four weeks against the four before them.
  const [p1, setP1] = useState({ from: addDays(props.today, -55), to: addDays(props.today, -27) });
  const [p2, setP2] = useState({ from: addDays(props.today, -27), to: addDays(props.today, 1) });

  // What was compared goes away when the exercise or a date changes, also if it is still coming.
  const ask = useLatest();
  const forget = () => {
    ask();
    setCmp(undefined);
  };
  const change = (set: typeof setP1, period: typeof p1) => {
    set(period);
    forget();
  };
  const selectExercise = (id: string) => {
    setExerciseId(id);
    forget();
    if (!id) setProgress(undefined);
  };

  useEffect(() => {
    if (!exerciseId) return;
    let live = true;
    api.getExerciseProgress(exerciseId, null).then(
      (p) => {
        if (!live) return;
        setProgress(p);
        setError(undefined);
      },
      (e) => {
        if (live) setError(errorMessage(e));
      },
    );
    return () => {
      live = false;
    };
  }, [exerciseId]);

  const compare = async () => {
    const wanted = ask();
    try {
      const result = await api.compareExercisePeriods(
        exerciseId,
        { from: localDayStartUtc(p1.from), to: localDayStartUtc(p1.to) },
        { from: localDayStartUtc(p2.from), to: localDayStartUtc(p2.to) },
      );
      if (!wanted()) return;
      setCmp(result);
      setError(undefined);
    } catch (e) {
      if (wanted()) setError(errorMessage(e));
    }
  };

  const unit = props.unit;
  return (
    <section className="sheet" aria-label="Progreso por ejercicio">
      <label className="field">
        <span>Ejercicio</span>
        <select value={exerciseId} onChange={(e) => selectExercise(e.target.value)}>
          <option value="">Elige un ejercicio…</option>
          {props.exercises.map((x) => (
            <option key={x.id} value={x.id}>
              {x.name.es}
            </option>
          ))}
        </select>
      </label>
      <p className="muted small">
        {SAME_EXERCISE_NOTE} {ESTIMATE_NOTE} Solo con series de carga externa, como mucho 10 repeticiones contando el RIR y RIR ≤ 2.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {progress && (
        <>
          {!progress.enough_for_trend && <p className="banner banner-warn">Aún no hay datos suficientes para ver una tendencia (menos de 3 registros).</p>}
          <ProgressChart progress={progress} unit={unit} />
          <table className="volume-table" aria-label="Registros del ejercicio">
            <thead>
              <tr>
                <th scope="col">Fecha</th>
                {progress.kind === "duration" && <th scope="col">Más tiempo</th>}
                <th scope="col">Mejor carga</th>
                {progress.kind === "load" && <th scope="col">1RM estimado</th>}
                <th scope="col">Reps totales</th>
                <th scope="col">Series</th>
              </tr>
            </thead>
            <tbody>
              {progress.points.map((pt, i) => (
                <tr key={i}>
                  <td>
                    {new Date(pt.started_at).toLocaleDateString("es-ES")}
                    {pt.session_id === null && " · Marca"}
                  </td>
                  {progress.kind === "duration" && <td>{pt.max_duration_s === null ? "—" : `${pt.max_duration_s} s`}</td>}
                  <td>{pt.best_load_kg === null ? "—" : `${formatLoad(pt.best_load_kg, unit)}${pt.best_load_reps ? ` × ${pt.best_load_reps}` : ""}`}</td>
                  {progress.kind === "load" && (
                    <td>
                      {pt.e1rm_kg !== null ? `≈ ${formatLoad(pt.e1rm_kg, unit)}` : pt.e1rm_excluded ? E1RM_EXCLUSION_LABELS[pt.e1rm_excluded] : "—"}
                      {pt.e1rm_without_rir ? ` (${WITHOUT_RIR_NOTE})` : ""}
                    </td>
                  )}
                  <td>{pt.total_reps}</td>
                  <td>{pt.working_sets}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <form
            className="inline-form"
            aria-label="Comparar periodos"
            onSubmit={(e) => {
              e.preventDefault();
              void compare();
            }}
          >
            <p className="muted small">Aquí solo cuentan los entrenamientos, no las marcas apuntadas a mano.</p>
            <fieldset>
              <legend>Periodo 1</legend>
              <label>
                Desde
                <input type="date" value={p1.from} onChange={(e) => change(setP1, { ...p1, from: e.target.value })} />
              </label>
              <label>
                Hasta (sin incluir)
                <input type="date" value={p1.to} onChange={(e) => change(setP1, { ...p1, to: e.target.value })} />
              </label>
            </fieldset>
            <fieldset>
              <legend>Periodo 2</legend>
              <label>
                Desde
                <input type="date" value={p2.from} onChange={(e) => change(setP2, { ...p2, from: e.target.value })} />
              </label>
              <label>
                Hasta (sin incluir)
                <input type="date" value={p2.to} onChange={(e) => change(setP2, { ...p2, to: e.target.value })} />
              </label>
            </fieldset>
            <button type="submit" className="btn">
              Comparar
            </button>
          </form>
          {cmp && (
            <div className="comparison" aria-label="Resultado de la comparación">
              <StatsTable a={cmp.first} b={cmp.second} unit={unit} external={cmp.external_load} />
              {cmp.conclusive ? (
                <p role="status">
                  {cmp.e1rm_delta_kg !== null
                    ? `${formatDelta(unit === "kg" ? cmp.e1rm_delta_kg : toDisplay(cmp.e1rm_delta_kg, "lb"), unit)} de 1RM estimado entre periodos (estimación). No sabemos si supera la variabilidad normal.`
                    : cmp.max_reps_delta !== null
                      ? `${formatDelta(cmp.max_reps_delta, "reps")} en la mejor serie entre periodos. No sabemos si supera la variabilidad normal.`
                      : "Sin datos comparables."}
                </p>
              ) : (
                <p role="status">Dentro de la variabilidad normal o sin datos suficientes: cada periodo necesita al menos 3 sesiones para comparar.</p>
              )}
            </div>
          )}
        </>
      )}
    </section>
  );
}

export function HistoryScreen(props: { today?: string; initialTab?: "records" | "progress"; initialWorkoutId?: number | null; onStartTraining?: () => void }) {
  const today = props.today ?? todayIso();
  const [tab, setTab] = useState(props.initialTab ?? "records");
  const [exercises, setExercises] = useState<Exercise[]>([]);
  const [unit, setUnit] = useState<WeightUnit>("kg");
  const [page, setPage] = useState<HistoryPage>();
  const [filter, setFilter] = useState({ from: "", to: "", exercise: "" });
  const [detail, setDetail] = useState<WorkoutView>();
  const [error, setError] = useState<string>();

  useEffect(() => {
    api.getExerciseLibrary().then((l) => setExercises(l.exercises), () => setExercises([]));
    api.getTrainingSettings().then((s) => setUnit(s.weight_unit), () => setUnit("kg"));
  }, []);
  const byId = useMemo(() => new Map(exercises.map((e) => [e.id, e])), [exercises]);
  const sorted = useMemo(() => [...exercises].sort((a, b) => a.name.es.localeCompare(b.name.es, "es")), [exercises]);

  const names = useMemo(() => byName(exercises), [exercises]);
  const filtered = filter.from !== "" || filter.to !== "" || filter.exercise !== "";

  const ask = useLatest();
  const load = useCallback(
    (offset: number) => {
      const wanted = ask();
      api
        .listWorkoutHistory({
          from: filter.from ? localDayStartUtc(filter.from) : null,
          to: filter.to ? localDayStartUtc(addDays(filter.to, 1)) : null,
          exercise_id: filter.exercise || null,
          limit: PAGE,
          offset,
        })
        .then(
          (p) => {
            if (!wanted()) return;
            setPage((prev) => (offset === 0 || !prev ? p : { total: p.total, items: [...prev.items, ...p.items] }));
            setError(undefined);
          },
          (e) => {
            if (wanted()) setError(errorMessage(e));
          },
        );
    },
    [ask, filter],
  );
  useEffect(() => load(0), [load]);
  const open = useCallback(async (id: number) => {
    try {
      setDetail(await api.getWorkout(id));
    } catch (e) {
      setError(errorMessage(e));
    }
  }, []);
  const initialWorkoutId = useRef(props.initialWorkoutId);
  useEffect(() => {
    // Only the id given on mount: later navigation is the user's.
    if (initialWorkoutId.current != null) void open(initialWorkoutId.current);
  }, [open]);

  return (
    <main className="history-screen">
      <header className="plan-head">
        <div>
          <h1>{tab === "records" ? "Historial" : "Progreso por ejercicio"}</h1>
        </div>
        <div className="segmented" role="group" aria-label="Sección">
          <button type="button" aria-pressed={tab === "records"} onClick={() => setTab("records")}>
            Registros
          </button>
          <button type="button" aria-pressed={tab === "progress"} onClick={() => setTab("progress")}>
            Progreso
          </button>
        </div>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {tab === "progress" ? (
        <ProgressPanel exercises={sorted} unit={unit} today={today} />
      ) : detail ? (
        <WorkoutDetail
          view={detail}
          exercises={byId}
          onBack={() => {
            setDetail(undefined);
            load(0);
          }}
          onChanged={(v) => {
            setDetail(v);
            load(0);
          }}
          onDeleted={() => {
            setDetail(undefined);
            load(0);
          }}
        />
      ) : (
        <>
          <Fold summary={filtered ? "Filtrar (con filtros)" : "Filtrar"}>
            <form className="filters" aria-label="Filtrar historial" onSubmit={(e) => e.preventDefault()}>
              <label className="field">
                <span>Desde</span>
                <input type="date" value={filter.from} onChange={(e) => setFilter({ ...filter, from: e.target.value })} />
              </label>
              <label className="field">
                <span>Hasta</span>
                <input type="date" value={filter.to} onChange={(e) => setFilter({ ...filter, to: e.target.value })} />
              </label>
              <label className="field grow">
                <span>Ejercicio</span>
                <select value={filter.exercise} onChange={(e) => setFilter({ ...filter, exercise: e.target.value })}>
                  <option value="">Todos</option>
                  {sorted.map((x) => (
                    <option key={x.id} value={x.id}>
                      {x.name.es}
                    </option>
                  ))}
                </select>
              </label>
            </form>
          </Fold>
          {page && page.items.length === 0 && filtered && <p className="muted">Ningún entrenamiento coincide con estos filtros.</p>}
          {page && page.items.length === 0 && !filtered && (
            <EmptyState title="Sin entrenamientos" exercise={byId.get("barbell-back-squat")} action={props.onStartTraining ? { label: "Ir a la sesión de hoy", onClick: props.onStartTraining } : undefined}>
              Todavía no hay entrenamientos registrados. El primero aparecerá aquí en cuanto lo termines.
            </EmptyState>
          )}
          <ul className="tile-grid" aria-label="Entrenamientos">
            {page?.items.map((w) => (
              <li key={w.id}>
                <WorkoutTile workout={w} exercises={names} onOpen={() => void open(w.id)} />
              </li>
            ))}
          </ul>
          {page && page.items.length < page.total && (
            <button type="button" className="btn btn-ghost" onClick={() => load(page.items.length)}>
              Cargar más ({page.total - page.items.length})
            </button>
          )}
        </>
      )}
    </main>
  );
}
