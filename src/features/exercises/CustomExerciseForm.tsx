import { useRef, useState, type FormEvent } from "react";
import { Fold } from "../../shared/Fold";
import { useFirstError } from "../../shared/useFirstError";
import type { CustomExerciseInput } from "../../ipc/bindings/CustomExerciseInput";
import type { EquipmentKind } from "../../ipc/bindings/EquipmentKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseLevel } from "../../ipc/bindings/ExerciseLevel";
import type { MovementPattern } from "../../ipc/bindings/MovementPattern";
import type { Participation } from "../../ipc/bindings/Participation";
import type { PrescriptionKind } from "../../ipc/bindings/PrescriptionKind";
import {
  EQUIPMENT_KIND_LABELS,
  KIND_LABELS,
  LEVEL_LABELS,
  MUSCLE_LABELS,
  PARTICIPATION_DISCLAIMER,
  PARTICIPATION_LABELS,
  PATTERN_LABELS,
} from "./labels";

const FORM_EQUIPMENT = Object.keys(EQUIPMENT_KIND_LABELS) as EquipmentKind[];

type Props = {
  /** Exercise being edited (custom) or used as a starting point (catalog). */
  initial?: Exercise;
  editing: boolean;
  onSave: (input: CustomExerciseInput) => Promise<{ error?: string; field?: string }>;
  onCancel: () => void;
};

function startInput(e?: Exercise, editing = false): CustomExerciseInput {
  if (!e) {
    return { name: "", pattern: "isolation-upper", equipment: ["machine"], level: "beginner", prescription_kind: "compound", muscles: [], notes: null, based_on: null };
  }
  return {
    name: editing ? e.name.es : `${e.name.es} (propio)`,
    pattern: e.pattern,
    equipment: [...new Set(e.equipment.flat())],
    level: e.level,
    prescription_kind: e.prescription_kind,
    muscles: e.muscles.map((m) => ({ muscle_id: m.muscle_id, participation: m.participation })),
    notes: editing ? e.description || null : null,
    based_on: editing ? (e.based_on ?? null) : e.origin === "catalog" ? e.id : null,
  };
}

export function CustomExerciseForm(props: Props) {
  const [input, setInput] = useState(() => startInput(props.initial, props.editing));
  const [error, setError] = useState<{ field?: string; message: string }>();
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  useFirstError(form, error);
  const set = (patch: Partial<CustomExerciseInput>) => setInput((i) => ({ ...i, ...patch }));
  const part = (m: string): Participation | "" => input.muscles.find((x) => x.muscle_id === m)?.participation ?? "";
  const main = input.muscles.find((x) => x.participation === "primary")?.muscle_id ?? "";
  /** Takes the place of the main one; the rest of the muscles stay as they were, also when
   * the exercise has two main ones and the other is chosen. */
  const setMain = (m: string) => {
    const both = part(m) === "primary";
    set({ muscles: [{ muscle_id: m, participation: "primary" }, ...input.muscles.filter((x) => x.muscle_id !== m && (both || x.muscle_id !== main))] });
  };
  const others = input.muscles.filter((x) => x.muscle_id !== main);
  const alsoMain = others.filter((x) => x.participation === "primary").map((x) => MUSCLE_LABELS[x.muscle_id]);
  const setPart = (m: string, p: Participation | "") =>
    set({ muscles: [...input.muscles.filter((x) => x.muscle_id !== m), ...(p ? [{ muscle_id: m, participation: p }] : [])] });

  async function submit(ev: FormEvent) {
    ev.preventDefault();
    setBusy(true);
    const r = await props.onSave(input);
    setBusy(false);
    if (r.error) setError({ field: r.field, message: r.error });
  }
  const fieldError = (f: string) => (error?.field === f ? error.message : undefined);

  return (
    <form ref={form} className="custom-form" onSubmit={submit} aria-labelledby="custom-title" noValidate>
      <h2 id="custom-title">{props.editing ? "Editar ejercicio propio" : "Crear ejercicio propio"}</h2>
      <div className="field">
        <label htmlFor="cx-name">Nombre</label>
        <input id="cx-name" value={input.name} maxLength={120} aria-invalid={!!fieldError("name")} onChange={(e) => set({ name: e.target.value })} />
        {fieldError("name") && <p className="field-error">{fieldError("name")}</p>}
      </div>
      <div className="form-row">
        <div className="field">
          <label htmlFor="cx-pattern">Patrón de movimiento</label>
          <select id="cx-pattern" value={input.pattern} onChange={(e) => set({ pattern: e.target.value as MovementPattern })}>
            {(Object.keys(PATTERN_LABELS) as MovementPattern[]).map((p) => (
              <option key={p} value={p}>
                {PATTERN_LABELS[p]}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="cx-level">Dificultad</label>
          <select id="cx-level" value={input.level} onChange={(e) => set({ level: e.target.value as ExerciseLevel })}>
            {(Object.keys(LEVEL_LABELS) as ExerciseLevel[]).map((l) => (
              <option key={l} value={l}>
                {LEVEL_LABELS[l]}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="cx-kind">Tipo de ejercicio</label>
          <select id="cx-kind" value={input.prescription_kind} onChange={(e) => set({ prescription_kind: e.target.value as PrescriptionKind })}>
            {(Object.keys(KIND_LABELS) as PrescriptionKind[]).map((k) => (
              <option key={k} value={k}>
                {KIND_LABELS[k]}
              </option>
            ))}
          </select>
        </div>
      </div>
      <fieldset className="group">
        <legend>Equipamiento</legend>
        <div className="check-grid">
          {FORM_EQUIPMENT.map((k) => (
            <label key={k} className="check">
              <input
                type="checkbox"
                checked={input.equipment.includes(k)}
                onChange={(e) => set({ equipment: e.target.checked ? [...input.equipment, k] : input.equipment.filter((x) => x !== k) })}
              />
              {EQUIPMENT_KIND_LABELS[k]}
            </label>
          ))}
        </div>
        {fieldError("equipment") && <p className="field-error">{fieldError("equipment")}</p>}
      </fieldset>
      <div className="field">
        <label htmlFor="cx-main">Músculo principal</label>
        <select id="cx-main" value={main} aria-invalid={!!fieldError("muscles")} onChange={(e) => setMain(e.target.value)}>
          <option value="" disabled>
            Elegir…
          </option>
          {Object.entries(MUSCLE_LABELS).map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </select>
        {fieldError("muscles") && <p className="field-error">{fieldError("muscles")}</p>}
      </div>
      <Fold summary={others.length === 0 ? "Otros músculos (opcional)" : `Otros músculos (${others.length})${alsoMain.length > 0 ? `. También principal: ${alsoMain.join(", ")}` : ""}`}>
        <div className="muscle-grid" role="group" aria-label="Músculos y participación">
          {Object.entries(MUSCLE_LABELS).map(([id, label]) => (
            <label key={id} className="muscle-row">
              <span>{label}</span>
              <select aria-label={`Participación de ${label}`} value={part(id)} onChange={(e) => setPart(id, e.target.value as Participation | "")}>
                <option value="">—</option>
                {(Object.keys(PARTICIPATION_LABELS) as Participation[]).map((p) => (
                  <option key={p} value={p}>
                    {PARTICIPATION_LABELS[p]}
                  </option>
                ))}
              </select>
            </label>
          ))}
        </div>
        <p className="muted small">{PARTICIPATION_DISCLAIMER}</p>
      </Fold>
      <div className="field">
        <label htmlFor="cx-notes">
          Notas <span className="optional">(opcional)</span>
        </label>
        <textarea id="cx-notes" rows={3} value={input.notes ?? ""} onChange={(e) => set({ notes: e.target.value })} />
        {fieldError("notes") && <p className="field-error">{fieldError("notes")}</p>}
      </div>
      <div className="settings-actions">
        {error && !error.field && (
          <p className="banner banner-error" role="alert">
            {error.message}
          </p>
        )}
        <button type="button" className="btn" onClick={props.onCancel}>
          Cancelar
        </button>
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar ejercicio
        </button>
      </div>
    </form>
  );
}
