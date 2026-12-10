// "My selection" for one muscle: reference, secondary and alternative exercises.
// Nothing is mandatory; every change is saved at once and keeps the history.
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ActiveSelection } from "../../ipc/bindings/ActiveSelection";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { SelectionEntry } from "../../ipc/bindings/SelectionEntry";
import type { SelectionPeriod } from "../../ipc/bindings/SelectionPeriod";
import type { SelectionRole } from "../../ipc/bindings/SelectionRole";
import { COVERAGE_LABELS, muscleLabel, ROLE_LABELS } from "./labels";
import { removeEntry, setAlternativeFor, setRole } from "./selectionEdit";
import type { Coverage } from "../../ipc/bindings/Coverage";

export function MuscleSelectionEditor(props: {
  muscleId: string;
  active: ActiveSelection[];
  byId: ReadonlyMap<string, Exercise>;
  coverage: Coverage;
  onChange: (entries: SelectionEntry[]) => Promise<string | undefined>;
  onOpen: (id: string) => void;
}) {
  const entries: SelectionEntry[] = props.active
    .filter((s) => s.muscle_id === props.muscleId)
    .map((s) => ({ exercise_id: s.exercise_id, role: s.role, alternative_for: s.alternative_for }));
  const [error, setError] = useState<string>();
  const [history, setHistory] = useState<SelectionPeriod[]>();
  const [showHistory, setShowHistory] = useState(false);

  useEffect(() => {
    if (!showHistory) return;
    let alive = true;
    api.getExerciseSelectionHistory(props.muscleId).then(
      (h) => alive && setHistory(h),
      (e) => alive && setError(errorMessage(e)),
    );
    return () => {
      alive = false;
    };
  }, [showHistory, props.muscleId, props.active]);

  async function apply(next: SelectionEntry[]) {
    setError(await props.onChange(next));
  }
  const name = (id: string) => props.byId.get(id)?.name.es ?? "Ejercicio no disponible";
  const anchors = entries.filter((e) => e.role !== "alternative");

  return (
    <section className="selection-editor" aria-labelledby="sel-title">
      <h3 id="sel-title">Mi selección · {muscleLabel(props.muscleId)}</h3>
      <p className="muted small">
        Cobertura: <strong data-coverage={props.coverage}>{COVERAGE_LABELS[props.coverage]}</strong>. No es obligatorio elegir ejercicios.
      </p>
      {entries.length === 0 ? (
        <p className="muted">Sin ejercicios seleccionados. Añade ejercicios de la lista.</p>
      ) : (
        <ul className="sel-list">
          {entries.map((e) => (
            <li key={e.exercise_id}>
              <button type="button" className="link-text" onClick={() => props.onOpen(e.exercise_id)}>
                {name(e.exercise_id)}
              </button>
              <label className="sr-label">
                <span className="sr-only">Rol de {name(e.exercise_id)}</span>
                <select value={e.role} onChange={(ev) => void apply(setRole(entries, e.exercise_id, ev.target.value as SelectionRole))}>
                  {(["reference", "secondary", "alternative"] as const).map((r) => (
                    <option key={r} value={r}>
                      {ROLE_LABELS[r]}
                    </option>
                  ))}
                </select>
              </label>
              {e.role === "alternative" && (
                <label className="sr-label">
                  <span className="sr-only">Sustituye a</span>
                  <select value={e.alternative_for ?? ""} onChange={(ev) => void apply(setAlternativeFor(entries, e.exercise_id, ev.target.value || null))}>
                    <option value="">Sustituye a…</option>
                    {anchors.map((a) => (
                      <option key={a.exercise_id} value={a.exercise_id}>
                        {name(a.exercise_id)}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              <button type="button" className="icon-btn" aria-label={`Quitar ${name(e.exercise_id)}`} onClick={() => void apply(removeEntry(entries, e.exercise_id))}>
                ×
              </button>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      <button type="button" className="link-text" aria-expanded={showHistory} onClick={() => setShowHistory((s) => !s)}>
        {showHistory ? "Ocultar historial" : "Ver historial de cambios"}
      </button>
      {showHistory && (
        <ul className="history" aria-label="Historial de selección">
          {(history ?? []).length === 0 && <li className="muted">Aún no hay cambios.</li>}
          {(history ?? []).map((p, i) => (
            <li key={i}>
              {name(p.exercise_id)} · {ROLE_LABELS[p.role]} · desde {p.started_at.slice(0, 10)}
              {p.ended_at ? ` hasta ${p.ended_at.slice(0, 10)}` : " (actual)"}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
