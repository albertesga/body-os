import { useState } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { RecordExerciseEdit } from "../../ipc/bindings/RecordExerciseEdit";
import type { SetInput } from "../../ipc/bindings/SetInput";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { formatNumber, parseNumber, toDisplay } from "../../shared/units";

// Edit of a closed record (spec workout-history, "Editar un entrenamiento
// registrado"). Everything is sent at once; Rust validates it again and rejects
// the whole edit if any value is invalid.

type SetDraft = {
  key: string;
  id: number | null;
  load: string;
  reps: string;
  duration: string;
  rir: string;
  rpe: string;
  pain: string;
  note: string;
  warmup: boolean;
  rest_s: number | null;
};

type ExerciseDraft = { id: number; name: string; sets: SetDraft[] };

const str = (n: number | null) => (n === null ? "" : formatNumber(n));

/** UTC instant → value of a `datetime-local` input in the user's zone. */
export function toLocalInput(utc: string): string {
  const d = new Date(utc);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}T${p(d.getHours())}:${p(d.getMinutes())}`;
}

/** `datetime-local` value (local zone) → UTC instant without milliseconds. */
export function fromLocalInput(local: string): string | null {
  const d = new Date(local);
  if (Number.isNaN(d.getTime())) return null;
  return d.toISOString().replace(/\.\d{3}Z$/, "Z");
}

function draftsOf(view: WorkoutView): ExerciseDraft[] {
  const unit = view.unit;
  return view.session.exercises.map((e) => ({
    id: e.id,
    name: e.exercise_name,
    sets: e.sets.map((s) => ({
      key: `s${s.id}`,
      id: s.id,
      load: s.values.load_kg === null ? "" : formatNumber(toDisplay(s.values.load_kg, unit)),
      reps: str(s.values.reps),
      duration: str(s.values.duration_s),
      rir: str(s.values.rir),
      rpe: str(s.values.rpe),
      pain: str(s.values.pain),
      note: s.values.note ?? "",
      warmup: s.values.is_warmup,
      rest_s: s.values.rest_s,
    })),
  }));
}

class FieldError {
  constructor(public path: string) {}
}

function toInput(d: SetDraft, unit: WeightUnit, path: string): SetInput {
  const num = (text: string, field: string, int: boolean) => {
    const n = parseNumber(text);
    if (n === undefined || (int && n !== null && !Number.isInteger(n))) throw new FieldError(`${path}.${field}`);
    return n;
  };
  return {
    load: num(d.load, "load", false),
    unit,
    reps: num(d.reps, "reps", true),
    duration_s: num(d.duration, "duration_s", true),
    rir: num(d.rir, "rir", true),
    rpe: num(d.rpe, "rpe", false),
    rest_s: d.rest_s,
    pain: num(d.pain, "pain", true),
    note: d.note.trim() ? d.note : null,
    is_warmup: d.warmup,
  };
}

export function RecordEditor(props: { view: WorkoutView; onSaved: (v: WorkoutView) => void; onCancel: () => void }) {
  const { session: s, unit } = props.view;
  const [exercises, setExercises] = useState(() => draftsOf(props.view));
  const [start, setStart] = useState(() => toLocalInput(s.started_at));
  const [minutes, setMinutes] = useState(() => String(Math.round((s.duration_s ?? 0) / 60)));
  const [note, setNote] = useState(s.note ?? "");
  const [error, setError] = useState<{ path: string | null; message: string }>();
  const [saving, setSaving] = useState(false);
  const [nextKey, setNextKey] = useState(0);

  const updateSet = (ei: number, si: number, patch: Partial<SetDraft>) =>
    setExercises((xs) => xs.map((e, i) => (i !== ei ? e : { ...e, sets: e.sets.map((x, j) => (j === si ? { ...x, ...patch } : x)) })));
  const removeSet = (ei: number, si: number) => setExercises((xs) => xs.map((e, i) => (i !== ei ? e : { ...e, sets: e.sets.filter((_, j) => j !== si) })));
  const addSet = (ei: number) => {
    setExercises((xs) =>
      xs.map((e, i) => {
        if (i !== ei) return e;
        const last = e.sets[e.sets.length - 1];
        const blank: SetDraft = { key: `n${nextKey}`, id: null, load: "", reps: "", duration: "", rir: "", rpe: "", pain: "", note: "", warmup: false, rest_s: null };
        // A new set copies load and reps of the last one, like the live screen.
        return { ...e, sets: [...e.sets, last ? { ...blank, load: last.load, reps: last.reps, duration: last.duration } : blank] };
      }),
    );
    setNextKey((k) => k + 1);
  };
  const removeExercise = (ei: number) => setExercises((xs) => xs.filter((_, i) => i !== ei));

  const save = async () => {
    setError(undefined);
    const startedAt = fromLocalInput(start);
    if (!startedAt) return setError({ path: "started_at", message: "Indica una fecha y hora válidas." });
    const m = parseNumber(minutes);
    if (m === undefined || m === null || !Number.isInteger(m) || m < 0) return setError({ path: "duration_s", message: "La duración debe ser un número entero de minutos." });
    // Unchanged minutes keep the exact seconds measured by the app.
    const duration = m === Math.round((s.duration_s ?? 0) / 60) && s.duration_s !== null ? s.duration_s : m * 60;
    let payload: RecordExerciseEdit[];
    try {
      payload = exercises.map((e, ei) => ({
        workout_exercise_id: e.id,
        sets: e.sets.map((x, si) => ({ id: x.id, input: toInput(x, unit, `exercises.${ei}.sets.${si}`) })),
      }));
    } catch (e) {
      if (e instanceof FieldError) return setError({ path: e.path, message: "Escribe un número válido." });
      throw e;
    }
    setSaving(true);
    try {
      const v = await api.updateWorkoutRecord(s.id, { started_at: startedAt, duration_s: duration, note: note.trim() ? note : null, exercises: payload });
      props.onSaved(v);
    } catch (e) {
      setError({ path: isAppError(e) ? (e.field ?? null) : null, message: errorMessage(e) });
    } finally {
      setSaving(false);
    }
  };

  const rowError = (ei: number, si: number) => (error?.path?.startsWith(`exercises.${ei}.sets.${si}.`) ? error.message : undefined);
  const invalid = (ei: number, si: number, field: string) => error?.path === `exercises.${ei}.sets.${si}.${field}`;
  const generalError = error && !(error.path ?? "").match(/^exercises\.\d+\.sets\.\d+\./) ? error.message : undefined;

  return (
    <form
      className="record-editor"
      aria-label="Editar entrenamiento"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <div className="record-editor-head">
        <label className="field">
          <span>Inicio</span>
          <input type="datetime-local" value={start} aria-invalid={error?.path === "started_at"} onChange={(e) => setStart(e.target.value)} />
        </label>
        <label className="field">
          <span>Duración (min)</span>
          <input inputMode="numeric" value={minutes} aria-invalid={error?.path === "duration_s"} onChange={(e) => setMinutes(e.target.value)} />
        </label>
        <label className="field grow">
          <span>Nota de la sesión</span>
          <textarea value={note} maxLength={500} rows={2} onChange={(e) => setNote(e.target.value)} />
        </label>
      </div>
      {generalError && (
        <p className="banner banner-error" role="alert">
          {generalError}
        </p>
      )}
      {exercises.length === 0 && <p className="muted">No queda ningún ejercicio. Si el entrenamiento sobra, elimínalo en vez de guardarlo vacío.</p>}
      <ol className="record-editor-exercises">
        {exercises.map((e, ei) => (
          <li key={e.id} className="record-editor-exercise">
            <div className="record-editor-exercise-head">
              <h3>{e.name}</h3>
              <button type="button" className="btn btn-ghost" onClick={() => removeExercise(ei)} aria-label={`Quitar ${e.name}`}>
                Quitar ejercicio
              </button>
            </div>
            {e.sets.length === 0 && <p className="muted small">Sin series: se guardará como omitido.</p>}
            <ol className="record-editor-sets">
              {e.sets.map((x, si) => {
                const label = `${e.name}, serie ${si + 1}`;
                const msg = rowError(ei, si);
                return (
                  <li key={x.key} className="record-editor-set" aria-label={label}>
                    <span className="set-number">{si + 1}</span>
                    <label>
                      Peso ({unit})
                      <input inputMode="decimal" value={x.load} aria-invalid={invalid(ei, si, "load")} onChange={(ev) => updateSet(ei, si, { load: ev.target.value })} />
                    </label>
                    <label>
                      Reps
                      <input inputMode="numeric" value={x.reps} aria-invalid={invalid(ei, si, "reps")} onChange={(ev) => updateSet(ei, si, { reps: ev.target.value })} />
                    </label>
                    <label>
                      Seg.
                      <input inputMode="numeric" value={x.duration} aria-invalid={invalid(ei, si, "duration_s")} onChange={(ev) => updateSet(ei, si, { duration: ev.target.value })} />
                    </label>
                    <label>
                      RIR
                      <input inputMode="numeric" value={x.rir} aria-invalid={invalid(ei, si, "rir")} onChange={(ev) => updateSet(ei, si, { rir: ev.target.value })} />
                    </label>
                    <label>
                      RPE
                      <input inputMode="decimal" value={x.rpe} aria-invalid={invalid(ei, si, "rpe")} onChange={(ev) => updateSet(ei, si, { rpe: ev.target.value })} />
                    </label>
                    <label>
                      Dolor
                      <input inputMode="numeric" value={x.pain} aria-invalid={invalid(ei, si, "pain")} onChange={(ev) => updateSet(ei, si, { pain: ev.target.value })} />
                    </label>
                    <label className="check">
                      <input type="checkbox" checked={x.warmup} onChange={(ev) => updateSet(ei, si, { warmup: ev.target.checked })} />
                      Calentamiento
                    </label>
                    <label className="grow">
                      Nota
                      <input value={x.note} maxLength={500} aria-invalid={invalid(ei, si, "note")} onChange={(ev) => updateSet(ei, si, { note: ev.target.value })} />
                    </label>
                    <button type="button" className="btn btn-ghost" onClick={() => removeSet(ei, si)} aria-label={`Quitar ${label}`}>
                      Quitar
                    </button>
                    {msg && (
                      <p className="field-error" role="alert">
                        {msg}
                      </p>
                    )}
                  </li>
                );
              })}
            </ol>
            {e.sets.length < 20 && (
              <button type="button" className="btn btn-ghost" onClick={() => addSet(ei)} aria-label={`Añadir serie a ${e.name}`}>
                + Serie
              </button>
            )}
          </li>
        ))}
      </ol>
      <div className="sheet-actions">
        <button type="button" className="btn btn-ghost" onClick={props.onCancel} disabled={saving}>
          Descartar
        </button>
        <button type="submit" className="btn btn-primary" disabled={saving}>
          Guardar cambios
        </button>
      </div>
    </form>
  );
}
