import { useMemo, useState } from "react";
import { errorMessage } from "../../ipc/api";
import type { AppError } from "../../ipc/bindings/AppError";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import type { RoutineVersionInput } from "../../ipc/bindings/RoutineVersionInput";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { SLOT_LABELS } from "./labels";

type Props = {
  view: RoutineView;
  exercises: Exercise[];
  onSave: (input: RoutineVersionInput) => Promise<void>;
  onCancel: () => void;
};

const num = (v: string) => (v === "" ? NaN : Number(v));

/** Editing form for one routine. Saving creates a new version in Rust, which
 * validates every value again. */
export function RoutineEditor({ view, exercises, onSave, onCancel }: Props) {
  const current = view.routine.current;
  const [name, setName] = useState(current.name);
  const [minutes, setMinutes] = useState(String(Math.round(current.target_duration_s / 60)));
  const [items, setItems] = useState<RoutineItem[]>(current.items.map((i) => ({ ...i })));
  const [note, setNote] = useState("");
  const [adding, setAdding] = useState("");
  const [error, setError] = useState<{ field: string | null; message: string }>();
  const [saving, setSaving] = useState(false);
  const byId = useMemo(() => new Map(exercises.map((e) => [e.id, e])), [exercises]);
  const visible = useMemo(() => exercises.filter((e) => !e.archived && !e.deprecated).sort((a, b) => a.name.es.localeCompare(b.name.es, "es")), [exercises]);
  const altsByIndex = new Map(current.items.map((it, i) => [it.exercise_id, view.alternatives[i] ?? []]));

  const patch = (i: number, p: Partial<RoutineItem>) => setItems((xs) => xs.map((x, j) => (j === i ? { ...x, ...p } : x)));
  const move = (i: number, d: -1 | 1) =>
    setItems((xs) => {
      const j = i + d;
      if (j < 0 || j >= xs.length) return xs;
      const next = [...xs];
      const [a, b] = [next[i], next[j]];
      if (!a || !b) return xs;
      next[i] = b;
      next[j] = a;
      return next;
    });
  const replace = (i: number, id: string) => {
    const e = byId.get(id);
    const timed = e?.prescription_kind === "isometric";
    setItems((xs) =>
      xs.map((x, j) =>
        j !== i
          ? x
          : {
              ...x,
              exercise_id: id,
              proposed: false,
              reps: timed ? null : (x.reps ?? { min: 8, max: 12 }),
              duration_s: timed ? (x.duration_s ?? { min: 20, max: 60 }) : null,
            },
      ),
    );
  };
  const add = () => {
    const e = byId.get(adding);
    if (!e) return;
    const timed = e.prescription_kind === "isometric";
    setItems((xs) => [
      ...xs,
      { exercise_id: e.id, slot: null, proposed: false, sets: 3, reps: timed ? null : { min: 8, max: 12 }, duration_s: timed ? { min: 20, max: 60 } : null, rir_target: timed ? null : 2, rest_s: 90, load_intent: null },
    ]);
    setAdding("");
  };

  const submit = async () => {
    setSaving(true);
    setError(undefined);
    try {
      await onSave({ routine_id: view.routine.id, name, target_duration_s: Math.round(num(minutes) * 60), items, note: note.trim() || null });
    } catch (e) {
      setError({ field: (e as AppError)?.field ?? null, message: errorMessage(e) });
    } finally {
      setSaving(false);
    }
  };

  const fieldError = (f: string) => (error?.field === f ? error.message : undefined);

  return (
    <form
      className="routine-editor"
      aria-label={`Editar ${current.name}`}
      onSubmit={(ev) => {
        ev.preventDefault();
        void submit();
      }}
    >
      <div className="form-row">
        <label className="field">
          <span>Nombre</span>
          <input value={name} onChange={(e) => setName(e.target.value)} aria-invalid={!!fieldError("name")} />
        </label>
        <label className="field">
          <span>Duración objetivo (min)</span>
          <input type="number" min={10} max={180} value={minutes} onChange={(e) => setMinutes(e.target.value)} aria-invalid={!!fieldError("target_duration_s")} />
        </label>
      </div>
      <ol className="edit-items">
        {items.map((it, i) => {
          const e = byId.get(it.exercise_id);
          const alts = altsByIndex.get(it.exercise_id) ?? [];
          const label = e?.name.es ?? "Ejercicio no disponible";
          return (
            <li key={`${it.exercise_id}-${i}`} className="edit-item" aria-label={label}>
              <div className="edit-item-head">
                <select aria-label={`Ejercicio ${i + 1}`} value={it.exercise_id} onChange={(ev) => replace(i, ev.target.value)}>
                  {!e && <option value={it.exercise_id}>{label}</option>}
                  {alts.length > 0 && (
                    <optgroup label="Alternativas compatibles">
                      {alts.map((id) => (
                        <option key={id} value={id}>
                          {byId.get(id)?.name.es ?? id}
                        </option>
                      ))}
                    </optgroup>
                  )}
                  <optgroup label="Biblioteca">
                    {visible.map((x) => (
                      <option key={x.id} value={x.id}>
                        {x.name.es}
                      </option>
                    ))}
                  </optgroup>
                </select>
                {it.slot && <span className="tag">{SLOT_LABELS[it.slot]}</span>}
                <span className="edit-item-actions">
                  <button type="button" className="icon-btn" aria-label={`Subir ${label}`} disabled={i === 0} onClick={() => move(i, -1)}>
                    ↑
                  </button>
                  <button type="button" className="icon-btn" aria-label={`Bajar ${label}`} disabled={i === items.length - 1} onClick={() => move(i, 1)}>
                    ↓
                  </button>
                  <button type="button" className="icon-btn" aria-label={`Quitar ${label}`} onClick={() => setItems((xs) => xs.filter((_, j) => j !== i))}>
                    ×
                  </button>
                </span>
              </div>
              <div className="edit-item-fields">
                <label>
                  Series
                  <input type="number" min={1} max={10} value={Number.isNaN(it.sets) ? "" : it.sets} aria-invalid={!!fieldError(`items.${i}.sets`)} onChange={(ev) => patch(i, { sets: num(ev.target.value) })} />
                </label>
                {it.reps ? (
                  <>
                    <label>
                      Reps mín.
                      <input type="number" min={1} max={50} value={it.reps.min} onChange={(ev) => patch(i, { reps: { ...it.reps!, min: num(ev.target.value) } })} />
                    </label>
                    <label>
                      Reps máx.
                      <input type="number" min={1} max={50} value={it.reps.max} onChange={(ev) => patch(i, { reps: { ...it.reps!, max: num(ev.target.value) } })} />
                    </label>
                  </>
                ) : (
                  <>
                    <label>
                      Seg. mín.
                      <input type="number" min={1} max={600} value={it.duration_s?.min ?? ""} onChange={(ev) => patch(i, { duration_s: { min: num(ev.target.value), max: it.duration_s?.max ?? 60 } })} />
                    </label>
                    <label>
                      Seg. máx.
                      <input type="number" min={1} max={600} value={it.duration_s?.max ?? ""} onChange={(ev) => patch(i, { duration_s: { min: it.duration_s?.min ?? 20, max: num(ev.target.value) } })} />
                    </label>
                  </>
                )}
                <label>
                  RIR
                  <input type="number" min={0} max={10} value={it.rir_target ?? ""} onChange={(ev) => patch(i, { rir_target: ev.target.value === "" ? null : num(ev.target.value) })} />
                </label>
                <label>
                  Descanso (s)
                  <input type="number" min={0} max={600} step={15} value={it.rest_s} onChange={(ev) => patch(i, { rest_s: num(ev.target.value) })} />
                </label>
                <label className="wide">
                  Carga
                  <input value={it.load_intent ?? ""} maxLength={120} onChange={(ev) => patch(i, { load_intent: ev.target.value || null })} />
                </label>
              </div>
              {fieldError(`items.${i}.sets`) && <p className="field-error">{fieldError(`items.${i}.sets`)}</p>}
            </li>
          );
        })}
      </ol>
      <div className="form-row">
        <select aria-label="Añadir ejercicio" value={adding} onChange={(e) => setAdding(e.target.value)}>
          <option value="">Añadir ejercicio…</option>
          {visible.map((x) => (
            <option key={x.id} value={x.id}>
              {x.name.es}
            </option>
          ))}
        </select>
        <button type="button" className="btn" disabled={!adding} onClick={add}>
          Añadir
        </button>
      </div>
      <label className="field">
        <span>Nota de la versión (opcional)</span>
        <input value={note} maxLength={500} onChange={(e) => setNote(e.target.value)} />
      </label>
      {error && (
        <p className="banner banner-error" role="alert">
          {error.message}
        </p>
      )}
      <div className="sheet-actions">
        <button type="button" className="btn btn-ghost" onClick={onCancel}>
          Cancelar
        </button>
        <button type="submit" className="btn btn-primary" disabled={saving}>
          Guardar versión nueva
        </button>
      </div>
    </form>
  );
}
