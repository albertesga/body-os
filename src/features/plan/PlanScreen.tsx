import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GeneratedPlan } from "../../ipc/bindings/GeneratedPlan";
import type { PlanOverview } from "../../ipc/bindings/PlanOverview";
import type { RoutineVersion } from "../../ipc/bindings/RoutineVersion";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { formatMinutes, todayIso } from "../../shared/dates";
import { formatRange } from "../exercises/labels";
import { FULL_BODY_NOTE, GOAL_LABELS, SLOT_LABELS } from "./labels";
import { RoutineEditor } from "./RoutineEditor";
import { VolumePanel } from "./VolumePanel";

/** "Workout A" → "Workout A2", "Workout A2" → "Workout A3". */
export function nextVariantName(name: string): string {
  const m = /^(.*?)(\d+)$/.exec(name);
  if (!m) return `${name}2`;
  return `${m[1]}${Number(m[2]) + 1}`;
}

function ItemLine({ ex, name, base }: { ex: RoutineView["routine"]["current"]["items"][number]; name: string; base?: RoutineView["suggestions"][number] }) {
  const dose = ex.reps ? `${ex.sets} × ${formatRange(ex.reps)} reps` : `${ex.sets} × ${formatRange(ex.duration_s ?? { min: 0, max: 0 }, " s")}`;
  return (
    <li className="routine-item">
      <div className="routine-item-main">
        <span className="ex-name">{name}</span>
        {ex.slot && <span className="tag">{SLOT_LABELS[ex.slot]}</span>}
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
          <summary>Base de los valores</summary>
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

export function PlanScreen(props: { catalog: AnatomyCatalog; today?: string }) {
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

  const run = useCallback(async (f: () => Promise<PlanOverview | void>) => {
    try {
      const p = await f();
      if (p) setPlan(p);
      setError(undefined);
      setRefresh((n) => n + 1);
    } catch (e) {
      setError(errorMessage(e));
      throw e;
    }
  }, []);

  useEffect(() => {
    api.getPlan().then(setPlan, (e) => setError(errorMessage(e)));
    api.getExerciseLibrary().then((l) => setExercises(l.exercises), (e) => setError(errorMessage(e)));
  }, []);

  if (!plan && !error) return <p className="loading">Cargando…</p>;
  const routines = plan?.routines ?? [];
  const hasAB = routines.some((r) => r.routine.kind !== "extra");

  return (
    <main className="plan">
      <header className="plan-head">
        <div>
          <p className="eyebrow">Plan semanal</p>
          <h1>Rutinas de fuerza</h1>
          {plan && (
            <p className="muted">
              Objetivo principal: {GOAL_LABELS[plan.goal] ?? "salud (tabla general)"} · duración máxima {formatMinutes(plan.max_session_duration_s)}
            </p>
          )}
        </div>
        <button type="button" className="btn btn-primary" onClick={() => api.previewTrainingPlan().then(setPreview, (e) => setError(errorMessage(e)))}>
          {hasAB ? "Regenerar desde mi selección" : "Generar desde mi selección"}
        </button>
      </header>
      <p className="muted small">{FULL_BODY_NOTE}</p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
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
                {r.name} · {formatMinutes(r.estimated_duration_s)} estimados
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
          {hasAB && <p className="banner">Se guardará como versión nueva de Workout A y B. Las versiones anteriores siguen en el historial.</p>}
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
          Aún no tienes rutinas. Genera Workout A y B desde los ejercicios que elegiste en el mapa.
        </p>
      )}

      <div className="routines">
        {routines.map((r) => (
          <article key={r.routine.id} className="routine-card" aria-label={r.routine.current.name}>
            <header className="routine-head">
              <div>
                <h2>{r.routine.current.name}</h2>
                <p className="muted small">
                  Versión {r.routine.current.version} · {formatMinutes(r.estimated_duration_s)} estimados · objetivo {formatMinutes(r.routine.current.target_duration_s)}
                  {r.routine.variant_of !== null && " · variante"}
                </p>
              </div>
              <div className="routine-actions">
                <button type="button" className="btn" onClick={() => setEditing(editing === r.routine.id ? null : r.routine.id)}>
                  Editar
                </button>
                <button type="button" className="btn btn-ghost" onClick={() => setHistory(history === r.routine.id ? null : r.routine.id)}>
                  Historial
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
                  onClick={() => run(() => api.createRoutine({ name: `Copia de ${r.routine.current.name}`, copy_of: r.routine.id, as_variant: false, first_exercise_id: null })).catch(() => {})}
                >
                  Duplicar
                </button>
                {r.routine.kind === "extra" && (
                  <button type="button" className="btn btn-ghost" onClick={() => run(() => api.setRoutineArchived(r.routine.id, true, today)).catch(() => {})}>
                    Archivar
                  </button>
                )}
              </div>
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
                }}
              />
            ) : (
              <ol className="routine-items">
                {r.routine.current.items.map((it, i) => (
                  <ItemLine key={`${it.exercise_id}-${i}`} ex={it} name={nameOf(it.exercise_id)} base={r.suggestions[i]} />
                ))}
              </ol>
            )}
            {history === r.routine.id && <Versions routineId={r.routine.id} names={names} />}
          </article>
        ))}
      </div>

      {plan && (
        <section className="sheet new-routine" aria-label="Nueva rutina">
          <h2>Rutina adicional</h2>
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
              Crear rutina
            </button>
          </div>
        </section>
      )}

      {plan && <VolumePanel catalog={props.catalog} today={today} refreshKey={refresh} />}
    </main>
  );
}
