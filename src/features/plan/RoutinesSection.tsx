import { useCallback, useEffect, useMemo, useRef, useState } from "react";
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
import { RoutineBuilder } from "./RoutineBuilder";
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

/** First free "Mi rutina N", so that a routine can be saved without typing. */
export function newRoutineName(names: string[]): string {
  let n = 1;
  while (names.includes(`Mi rutina ${n}`)) n += 1;
  return `Mi rutina ${n}`;
}

/** The user's routines with their exercises drawn. Creating and editing are one tap away;
 * versions, values and weekly volume stay folded until they are needed. */
export function RoutinesSection(props: {
  catalog: AnatomyCatalog;
  today?: string;
  onStart?: (routineId: number) => void;
  onOpenExercise?: (id: string) => void;
  /** Grows when the week or a routine is changed elsewhere in the screen. */
  refreshKey?: number;
  /** Sessions were created, edited or archived. */
  onChanged?: () => void;
}) {
  const today = props.today ?? todayIso();
  const [plan, setPlan] = useState<PlanOverview>();
  const [exercises, setExercises] = useState<Exercise[]>([]);
  const [preview, setPreview] = useState<GeneratedPlan>();
  const [error, setError] = useState<string>();
  /** Routine open in the builder; "new" for one from scratch. */
  const [building, setBuilding] = useState<RoutineView | "new">();
  const [removed, setRemoved] = useState<{ id: number; name: string }>();
  const [history, setHistory] = useState<number | null>(null);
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
      setRemoved(undefined);
      setRefresh((n) => n + 1);
      onChanged?.();
    } catch (e) {
      setError(errorMessage(e));
      throw e;
    }
  }, [onChanged]);

  useEffect(() => {
    api.getPlan().then(setPlan, (e) => setError(errorMessage(e)));
  }, [props.refreshKey]);

  useEffect(() => {
    api.getExerciseLibrary().then((l) => setExercises(l.exercises), (e) => setError(errorMessage(e)));
  }, []);

  // The notice takes the focus the removed card had, and comes into view with it.
  const undoRef = useRef<HTMLParagraphElement>(null);
  useEffect(() => {
    if (removed) undoRef.current?.focus();
  }, [removed]);

  const saved = (p: PlanOverview) => {
    setPlan(p);
    setBuilding(undefined);
    setRemoved(undefined);
    setError(undefined);
    setRefresh((n) => n + 1);
    onChanged?.();
  };

  if (!plan && !error) return <p className="loading">Cargando…</p>;
  const routines = plan?.routines ?? [];
  const hasAB = routines.some((r) => r.routine.kind !== "extra");

  return (
    <section className="routines-section" aria-labelledby="routines-title">
      <header className="page-head">
        <h2 id="routines-title">Mis rutinas</h2>
        <div className="head-actions">
          <button type="button" className="btn btn-ghost" onClick={() => api.previewTrainingPlan().then(setPreview, (e) => setError(errorMessage(e)))}>
            {hasAB ? "Rehacer A y B" : "Que las proponga la app"}
          </button>
          <button type="button" className="btn btn-primary" onClick={() => setBuilding("new")}>
            Crear rutina
          </button>
        </div>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      {removed && (
        <p className="banner undo" role="status" tabIndex={-1} ref={undoRef}>
          Has quitado {removed.name}.{" "}
          <button
            type="button"
            className="btn-text"
            onClick={() => run(() => api.setRoutineArchived(removed.id, false, today)).catch(() => {})}
          >
            Deshacer
          </button>{" "}
          <span className="muted">También sale de tu semana: si la recuperas, vuelve a ponerla en sus días.</span>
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
          Aún no tienes rutinas. Crea la tuya o deja que la app te proponga dos sesiones con tu material y tus objetivos.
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
              <div className="routine-actions">
                <button type="button" className="btn" aria-label={`Editar ${name}`} onClick={() => setBuilding(r)}>
                  Editar
                </button>
                <button type="button" className="btn btn-ghost" aria-label={`Quitar ${name}`} onClick={() => run(() => api.setRoutineArchived(r.routine.id, true, today)).then(() => setRemoved({ id: r.routine.id, name }), () => {})}>
                  Quitar
                </button>
              </div>
              <details className="fold">
                <summary>Copias, versiones y detalles</summary>
                <div className="routine-actions">
                  <button type="button" className="btn btn-ghost" onClick={() => setHistory(history === r.routine.id ? null : r.routine.id)}>
                    Versiones
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => run(() => api.createRoutine({ name: nextVariantName(r.routine.current.name), copy_of: r.routine.id, as_variant: true, items: [], target_duration_s: null })).catch(() => {})}
                  >
                    Crear variante
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    onClick={() => run(() => api.createRoutine({ name: `Copia de ${name}`, copy_of: r.routine.id, as_variant: false, items: [], target_duration_s: null })).catch(() => {})}
                  >
                    Duplicar
                  </button>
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
        <p className="muted small">Los has elegido, pero no están en ninguna rutina: {plan.unused_exercises.map(nameOf).join(", ")}.</p>
      )}

      {plan && plan.archived.length > 0 && (
        <details className="fold">
          <summary>Rutinas quitadas ({plan.archived.length})</summary>
          <ul className="archived" aria-label="Rutinas quitadas">
            {plan.archived.map((r) => (
              <li key={r.id}>
                {sessionName(r.name)}{" "}
                <button type="button" className="btn btn-ghost" aria-label={`Recuperar ${sessionName(r.name)}`} onClick={() => run(() => api.setRoutineArchived(r.id, false, today)).catch(() => {})}>
                  Recuperar
                </button>
              </li>
            ))}
          </ul>
        </details>
      )}

      {plan && (
        <details className="fold">
          <summary>Series por músculo cada semana</summary>
          <p className="muted">
            Objetivo principal: {GOAL_LABELS[plan.goal] ?? "salud (tabla general)"}. {FULL_BODY_NOTE}
          </p>
          <VolumePanel catalog={props.catalog} today={today} refreshKey={refresh + (props.refreshKey ?? 0)} />
        </details>
      )}

      {building && plan && <Builder view={building === "new" ? undefined : building} names={[...routines.map((r) => r.routine.current.name), ...plan.archived.map((r) => r.name)]} exercises={exercises} onClose={() => setBuilding(undefined)} onSaved={saved} />}
    </section>
  );
}

/** The builder for a new routine, or for the next version of an existing one. */
function Builder(props: { view?: RoutineView; names: string[]; exercises: Exercise[]; onClose: () => void; onSaved: (plan: PlanOverview) => void }) {
  const current = props.view?.routine.current;
  // "Workout A" reads "Sesión A": keep the stored name unless it is changed.
  const shown = current ? sessionName(current.name) : newRoutineName(props.names);
  const [draft] = useState({ name: shown, items: current?.items ?? [], target_duration_s: current?.target_duration_s ?? null });
  return (
    <RoutineBuilder
      title={current ? `Editar ${shown}` : "Crear rutina"}
      draft={draft}
      alternatives={new Map(current?.items.map((it, i) => [it.exercise_id, props.view?.alternatives[i] ?? []]))}
      withNote={current !== undefined}
      exercises={props.exercises}
      saveLabel={current ? "Guardar cambios" : "Guardar rutina"}
      onClose={props.onClose}
      onSave={async (d) => {
        const name = current && d.name === shown ? current.name : d.name;
        props.onSaved(
          props.view
            ? await api.saveRoutineVersion({ routine_id: props.view.routine.id, name, target_duration_s: d.target_duration_s ?? props.view.routine.current.target_duration_s, items: d.items, note: d.note })
            : await api.createRoutine({ name, copy_of: null, as_variant: false, items: d.items, target_duration_s: d.target_duration_s }),
        );
      }}
    />
  );
}
