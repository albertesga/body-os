import type { CriterionKind } from "../../ipc/bindings/CriterionKind";
import type { StageInput } from "../../ipc/bindings/StageInput";
import { parseNumber } from "../../shared/units";

export type EditableStage = StageInput & { reached?: boolean; key: string };

let seq = 0;
export const newKey = () => `n${++seq}`;

/** Edits a progression: rename, add, move and remove stages. Reached stages cannot be
 * removed (Rust checks it again). Limits: 2–20 stages, names up to 120 characters. */
export function StageEditor(props: { stages: EditableStage[]; onChange: (s: EditableStage[]) => void }) {
  const { stages, onChange } = props;
  const set = (i: number, patch: Partial<EditableStage>) => onChange(stages.map((s, j) => (i === j ? { ...s, ...patch } : s)));
  const move = (i: number, d: number) => {
    const next = [...stages];
    const [s] = next.splice(i, 1);
    next.splice(i + d, 0, s!);
    onChange(next);
  };
  return (
    <div className="stage-editor">
      <ol>
        {stages.map((s, i) => (
          <li key={s.key}>
            <input
              aria-label={`Nombre de la etapa ${i + 1}`}
              value={s.name}
              maxLength={120}
              onChange={(e) => set(i, { name: e.target.value })}
            />
            <select
              aria-label={`Criterio de la etapa ${i + 1}`}
              value={s.criterion?.kind ?? "none"}
              onChange={(e) => {
                const k = e.target.value as CriterionKind | "none";
                set(i, { criterion: k === "none" ? null : { kind: k, value: s.criterion?.value ?? 10 } });
              }}
            >
              <option value="none">Logrado</option>
              <option value="seconds">Segundos</option>
              <option value="reps">Repeticiones</option>
            </select>
            {s.criterion && (
              <input
                aria-label={`Valor del criterio de la etapa ${i + 1}`}
                inputMode="decimal"
                className="narrow"
                value={String(s.criterion.value).replace(".", ",")}
                onChange={(e) => {
                  const v = parseNumber(e.target.value);
                  if (typeof v === "number") set(i, { criterion: { kind: s.criterion!.kind, value: v } });
                }}
              />
            )}
            <button type="button" className="btn btn-ghost small" aria-label={`Subir etapa ${i + 1}`} disabled={i === 0} onClick={() => move(i, -1)}>
              ↑
            </button>
            <button
              type="button"
              className="btn btn-ghost small"
              aria-label={`Bajar etapa ${i + 1}`}
              disabled={i === stages.length - 1}
              onClick={() => move(i, 1)}
            >
              ↓
            </button>
            <button
              type="button"
              className="btn btn-ghost small"
              aria-label={`Quitar etapa ${i + 1}`}
              disabled={s.reached || stages.length <= 2}
              title={s.reached ? "Etapa lograda: no se puede quitar" : undefined}
              onClick={() => onChange(stages.filter((_, j) => j !== i))}
            >
              Quitar
            </button>
          </li>
        ))}
      </ol>
      <button
        type="button"
        className="btn btn-ghost small"
        disabled={stages.length >= 20}
        onClick={() => onChange([...stages, { id: null, name: "", criterion: null, key: newKey() }])}
      >
        Añadir etapa
      </button>
    </div>
  );
}

export const toStageInputs = (s: EditableStage[]): StageInput[] => s.map(({ id, name, criterion }) => ({ id, name, criterion }));
