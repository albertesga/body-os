import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GeneratedPlan } from "../../ipc/bindings/GeneratedPlan";
import type { PlanOverview } from "../../ipc/bindings/PlanOverview";
import type { RoutineVersion } from "../../ipc/bindings/RoutineVersion";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { formatMinutes, todayIso } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import { zoneOf } from "../../shared/zones";
import { formatRange } from "../exercises/labels";
import { doseText } from "../today/session";
import { FULL_BODY_NOTE, GOAL_LABELS, SLOT_LABELS } from "./labels";
import { RoutineEditor } from "./RoutineEditor";
import { VolumePanel } from "./VolumePanel";

/** "Workout A" → "Workout A2", "Workout A2" → "Workout A3". */
export function nextVariantName(name: string): string {
  const m = /^(.*?)(\d+)$/.exec(name);
  if (!m) return `${name}2`;
  return `${m[1]}${Number(m[2]) + 1}`;
}

/** Sets, effort, rest and where each value comes from, inside "Detalles y opciones". */
function ItemDetail({ ex, name, base }: { ex: RoutineView["routine"]["current"]["items"][number]; name: string; base?: RoutineView["suggestions"][number] }) {
  const dose = ex.reps ? `${ex.sets} × ${formatRange(ex.reps)} reps` : `${ex.sets} × ${formatRange(ex.duration_s ?? { min: 0, max: 0 }, " s")}`;
  return (
    <li className="routine-item">
      <div className="routine-item-main">
        <strong>{name}</strong>
        {ex.slot && <span className="muted">{SLOT_LABELS[ex.slot]}</span>}
        {ex.proposed && <span className="tag tag-proposed">Propuesto</span>}
      </div>
      <div className="routine-item-dose">
        <span>{dose}</span>
        {ex.rir_target !== null && <span>RIR {ex.rir_target}</span>}
        <span>Descanso {ex.rest_s} s</span>
        {ex.load_intent && <span>{ex.load_intent}</span>}
      </div>
      {base && (
        <details className="bases">
          <summary>De dónde salen estos valores</summary>
          <ul>
            {base.bases.map((b, i) => (
              <li key={i}>
                <span className={b.verified ? "tag tag-verified" : "tag"}>{b.verified ? "Verificado" : "Heurística"}</span> {b.text}
              </li>
            ))}
            {base.notes.map((n, i) => (
              <li key={`n${i}`} className="muted">
                {n}
              </li>
            ))}
          </ul>
        </details>
      )}
    </li>
  );
}

function Versions({ routineId, names }: { routineId: number; names: Map<string, string> }) {
  const [versions, setVersions] = useState<RoutineVersion[]>();
  useEffect(() => {
    api.getRoutineVersions(routineId).then(setVersions, () => setVersions([]));
  }, [routineId]);
  if (!versions) return <p className="muted">Cargando historial…</p>;
  return (
    <ol className="versions" aria-label="Historial de versiones">
      {versions.map((v) => (
        <li key={v.id}>
          <details>
            <summary>
              Versión {v.version} · {new Date(v.created_at).toLocaleString("es-ES")} · {v.items.length} ejercicios
              {v.note ? ` · ${v.note}` : ""}
            </summary>
            <ul>
              {v.items.map((i, k) => (
                <li key={k}>
                  {names.get(i.exercise_id) ?? i.exercise_id}: {i.sets} series
                </li>
              ))}
            </ul>
          </details>
        </li>
      ))}
    </ol>
  );
}

/** The user's sessions with their exercises drawn; editing, versions and weekly volume
 * stay folded until they are needed. */
export function RoutinesSection(props: {
  catalog: AnatomyCatalog;
  today?: string;
  onStart?: (routineId: number) => void;
  onOpenExercise?: (id: string) => void;
  /** Sessions were created, edited or archived. */
  onChanged?: () => void;
}) {
  const today = props.today ?? todayIso();
  const [plan, setPlan] = useState<PlanOverview>();
  const [exercises, setExercises] = useState<Exercise[]>([]);
  const [preview, setPreview] = useState<GeneratedPlan>();
  const [error, setError] = useState<string>();
  const [editing, setEditing] = useState<number | null>(null);
  const [history, setHistory] = useState<number | null>(null);
  const [newName, setNewName] = useState("");
  const [newFirst, setNewFirst] = useState("");
  const [refresh, setRefresh] = useState(0);
  const names = useMemo(() => new Map(exercises.map((e) => [e.id, e.name.es])), [exercises]);
  const nameOf = (id: string) => names.get(id) ?? "Ejercicio no disponible";

  const byId = useMemo(() => new Map(exercises.map((e) => [e.id, e])), [exercises]);
  const { onChanged } = props;

  const run = useCallback(async (f: () => Promise<PlanOverview | void>) => {
    try {
      const p = await f();
      if (p) setPlan(p);
      setError(undefined);
      setRefresh((n) => n + 1);
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
      throw e;
    }
  }, [onChanged]);

  useEffect(() => {
    api.getPlan().then(setPlan, (e) => setError(errorMessage(e)));
    api.getExerciseLibrary().then((l) => setExercises(l.exercises), (e) => setError(errorMessage(e)));
  }, []);

  if (!plan && !error) return <p className="loading">Cargando…</p>;
  const routines = plan?.routines ?? [];
  const hasAB = routines.some((r) => r.routine.kind !== "extra");

  return (
    <section className="routines-section" aria-labelledby="routines-title">
      <header className="page-head">
        <h2 id="routines-title">Tus sesiones</h2>
        <button type="button" className={hasAB ? "btn btn-ghost" : "btn btn-primary"} onClick={() => api.previewTrainingPlan().then(setPreview, (e) => setError(errorMessage(e)))}>
          {hasAB ? "Volver a crearlas" : "Crear mis sesiones"}
        </button>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {plan && !preview && plan.notes.length > 0 && (
        <aside className="health-note" aria-label="Antes de empezar">
          {plan.notes.map((n) => (
            <p key={n}>{n}</p>
          ))}
        </aside>
      )}

      {preview && (
        <section className="sheet preview" aria-label="Vista previa del plan">
          <h2>Vista previa</h2>
          {preview.notes.length > 0 && (
            <ul className="banner plan-notes" aria-label="Avisos de salud">
              {preview.notes.map((n) => (
                <li key={n}>{n}</li>
              ))}
            </ul>
          )}
          {preview.routines.map((r) => (
            <div key={r.kind}>
              <h3>
                {sessionName(r.name)}, {formatMinutes(r.estimated_duration_s)} aprox.
              </h3>
              <ol>
                {r.items.map((i) => (
                  <li key={i.exercise_id}>
                    {nameOf(i.exercise_id)} {i.slot && <span className="muted">({SLOT_LABELS[i.slot]})</span>} {i.proposed && <span className="tag tag-proposed">Propuesto</span>}
                  </li>
                ))}
              </ol>
              {r.empty_slots.map((s) => (
                <p key={s.slot} className="muted small">
                  {SLOT_LABELS[s.slot]}: {s.reason}
                </p>
              ))}
            </div>
          ))}
          {preview.unused_exercises.length > 0 && (
            <p className="muted small">No usado (no encaja en ningún hueco): {preview.unused_exercises.map(nameOf).join(", ")}</p>
          )}
          {hasAB && <p className="banner">Se guardará como versión nueva de las sesiones A y B. Las versiones anteriores siguen en el historial.</p>}
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" onClick={() => setPreview(undefined)}>
              Cancelar
            </button>
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => run(() => api.applyTrainingPlan(today)).then(() => setPreview(undefined), () => {})}
            >
              {hasAB ? "Guardar como versión nueva" : "Guardar plan"}
            </button>
          </div>
        </section>
      )}

      {routines.length === 0 && !preview && (
        <p className="empty" role="status">
          Aún no tienes sesiones. Créalas a partir de tu material, tus objetivos y los ejercicios que hayas elegido.
        </p>
      )}

      <div className="session-cards">
        {routines.map((r) => {
          const name = sessionName(r.routine.current.name);
          const items = r.routine.current.items;
          const lead = items.map((i) => byId.get(i.exercise_id)).find((e) => e !== undefined);
          return (
            <article key={r.routine.id} aria-label={name}>
              <header className="session-head" data-zone={lead ? zoneOf(lead) : "push"}>
                <div>
                  <h3 className="display">{name}</h3>
                  <p>Unos {formatMinutes(r.estimated_duration_s)}</p>
                </div>
                {props.onStart && (
                  <button type="button" className="btn btn-on" aria-label={`Empezar ${name}`} onClick={() => props.onStart?.(r.routine.id)}>
                    Empezar
                  </button>
                )}
              </header>
              {r.exceeds_max_duration && (
                <p className="banner banner-warn" role="note">
                  La duración estimada ({formatMinutes(r.estimated_duration_s)}) supera tu máximo ({plan && formatMinutes(plan.max_session_duration_s)}). No se recorta nada: ajústala si quieres.
                </p>
              )}
              {editing === r.routine.id ? (
                <RoutineEditor
                  view={r}
                  exercises={exercises}
                  onCancel={() => setEditing(null)}
                  onSave={async (input) => {
                    const p = await api.saveRoutineVersion(input);
                    setPlan(p);
                    setEditing(null);
                    setRefresh((n) => n + 1);
                    onChanged?.();
                  }}
                />
              ) : (
                <ol className="session-list" aria-label={`Ejercicios de ${name}`}>
                  {items.map((it, i) => {
                    const e = byId.get(it.exercise_id);
                    return (
                      <li key={`${it.exercise_id}-${i}`}>
                        <button type="button" className="session-item" disabled={!e || !props.onOpenExercise} onClick={() => props.onOpenExercise?.(it.exercise_id)}>
                          <span className="thumb" data-zone={e && zoneOf(e)}>
                            <ExerciseArt exercise={e ?? { name: { es: "?", en: "?" } }} decorative />
                          </span>
                          <span className="ex-name">{nameOf(it.exercise_id)}</span>
                          <span className="muted">{doseText(it)}</span>
                        </button>
                      </li>
                    );
                  })}
                </ol>
              )}
              <details className="fold">
                <summary>Editar y detalles</summary>
                <div className="routine-actions">
                  <button type="button" className="btn btn-primary" onClick={() => setEditing(editing === r.routine.id ? null : r.routine.id)}>
                    Editar
                  </button>
                  <button type="button" className="btn btn-ghost" onClick={() => setHistory(history === r.routine.id ? null : r.routine.id)}>
                    Versiones
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => run(() => api.createRoutine({ name: nextVariantName(r.routine.current.name), copy_of: r.routine.id, as_variant: true, first_exercise_id: null })).catch(() => {})}
                  >
                    Crear variante
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => run(() => api.createRoutine({ name: `Copia de ${name}`, copy_of: r.routine.id, as_variant: false, first_exercise_id: null })).catch(() => {})}
                  >
                    Duplicar
                  </button>
                  {r.routine.kind === "extra" && (
                    <button type="button" className="btn btn-ghost" onClick={() => run(() => api.setRoutineArchived(r.routine.id, true, today)).catch(() => {})}>
                      Archivar
                    </button>
                  )}
                </div>
                {history === r.routine.id && <Versions routineId={r.routine.id} names={names} />}
                <p className="muted small">
                  Versión {r.routine.current.version}, objetivo de {formatMinutes(r.routine.current.target_duration_s)}
                  {r.routine.variant_of !== null && ", variante"}
                </p>
                <ol className="routine-items">
                  {items.map((it, i) => (
                    <ItemDetail key={`${it.exercise_id}-${i}`} ex={it} name={nameOf(it.exercise_id)} base={r.suggestions[i]} />
                  ))}
                </ol>
                {r.empty_slots.map((s) => (
                  <p key={s.slot} className="muted small">
                    {SLOT_LABELS[s.slot]}: {s.reason}
                  </p>
                ))}
              </details>
            </article>
          );
        })}
      </div>

      {plan && plan.unused_exercises.length > 0 && (
        <p className="muted small">Los has elegido, pero no tienen sitio en estas sesiones: {plan.unused_exercises.map(nameOf).join(", ")}.</p>
      )}

      {plan && (
        <details className="fold" role="group" aria-label="Nueva sesión">
          <summary>Crear otra sesión</summary>
          <div className="form-row">
            <label className="field">
              <span>Nombre</span>
              <input value={newName} onChange={(e) => setNewName(e.target.value)} />
            </label>
            <label className="field">
              <span>Primer ejercicio</span>
              <select value={newFirst} onChange={(e) => setNewFirst(e.target.value)}>
                <option value="">Elige…</option>
                {exercises
                  .filter((e) => !e.archived && !e.deprecated)
                  .map((e) => (
                    <option key={e.id} value={e.id}>
                      {e.name.es}
                    </option>
                  ))}
              </select>
            </label>
            <button
              type="button"
              className="btn"
              onClick={() =>
                run(() => api.createRoutine({ name: newName, copy_of: null, as_variant: false, first_exercise_id: newFirst || null })).then(() => {
                  setNewName("");
                  setNewFirst("");
                }, () => {})
              }
            >
              Crear sesión
            </button>
          </div>
        </details>
      )}

      {plan && (
        <details className="fold">
          <summary>Series por músculo cada semana</summary>
          <p className="muted">
            Objetivo principal: {GOAL_LABELS[plan.goal] ?? "salud (tabla general)"}. {FULL_BODY_NOTE}
          </p>
          <VolumePanel catalog={props.catalog} today={today} refreshKey={refresh} />
        </details>
      )}
    </section>
  );
}
