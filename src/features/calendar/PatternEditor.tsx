import { useState } from "react";
import { errorMessage } from "../../ipc/api";
import type { EntryKind } from "../../ipc/bindings/EntryKind";
import type { PatternSlot } from "../../ipc/bindings/PatternSlot";
import type { RoutineSummary } from "../../ipc/bindings/RoutineSummary";
import type { Weekday } from "../../ipc/bindings/Weekday";
import { sessionName, WEEKDAY_OPTIONS } from "../../shared/labels";
import { ENTRY_KIND_LABELS } from "../plan/labels";

/** Weekly pattern: what goes on each weekday. Saving refills the next 12 weeks
 * without touching sessions moved by hand, completed or skipped. */
export function PatternEditor(props: { pattern: PatternSlot[]; routines: RoutineSummary[]; onSave: (slots: PatternSlot[]) => Promise<void> }) {
  const [slots, setSlots] = useState<PatternSlot[]>(props.pattern);
  const [error, setError] = useState<string>();
  const [saved, setSaved] = useState(false);
  const patch = (i: number, p: Partial<PatternSlot>) => setSlots((xs) => xs.map((x, j) => (j === i ? { ...x, ...p } : x)));
  const strength = slots.filter((s) => s.kind === "strength").length;

  return (
    <details className="fold pattern">
      <summary>Días fijos de la semana</summary>
      <p className="muted small">Rellena las próximas 12 semanas. Las sesiones que hayas movido, completado u omitido no cambian.</p>
      {strength < 2 && <p className="banner banner-warn">Hay {strength} {strength === 1 ? "día" : "días"} de fuerza: el mínimo recomendado es 2.</p>}
      <ul className="pattern-rows">
        {slots.map((s, i) => (
          <li key={i} className="form-row">
            <select aria-label={`Día ${i + 1}`} value={s.weekday} onChange={(e) => patch(i, { weekday: e.target.value as Weekday })}>
              {WEEKDAY_OPTIONS.map((w) => (
                <option key={w.id} value={w.id}>
                  {w.label}
                </option>
              ))}
            </select>
            <select
              aria-label={`Tipo ${i + 1}`}
              value={s.kind}
              onChange={(e) => {
                const kind = e.target.value as EntryKind;
                patch(i, kind === "strength" ? { kind, title: null, routine_id: props.routines[0]?.id ?? null } : { kind, routine_id: null, title: s.title ?? ENTRY_KIND_LABELS[kind] });
              }}
            >
              {(Object.keys(ENTRY_KIND_LABELS) as EntryKind[]).map((k) => (
                <option key={k} value={k}>
                  {ENTRY_KIND_LABELS[k]}
                </option>
              ))}
            </select>
            {s.kind === "strength" ? (
              <select aria-label={`Rutina ${i + 1}`} value={s.routine_id ?? ""} onChange={(e) => patch(i, { routine_id: Number(e.target.value) })}>
                {props.routines.map((r) => (
                  <option key={r.id} value={r.id}>
                    {sessionName(r.current.name)}
                  </option>
                ))}
              </select>
            ) : (
              <input aria-label={`Título ${i + 1}`} value={s.title ?? ""} onChange={(e) => patch(i, { title: e.target.value })} />
            )}
            <button type="button" className="icon-btn" aria-label={`Quitar fila ${i + 1}`} onClick={() => setSlots((xs) => xs.filter((_, j) => j !== i))}>
              ×
            </button>
          </li>
        ))}
      </ul>
      <div className="sheet-actions">
        <button type="button" className="btn btn-ghost" onClick={() => setSlots((xs) => [...xs, { weekday: "tuesday", kind: "sport", routine_id: null, title: "Pádel", duration_s: 5400 }])}>
          Añadir otro día
        </button>
        <button
          type="button"
          className="btn btn-primary"
          onClick={async () => {
            try {
              await props.onSave(slots);
              setError(undefined);
              setSaved(true);
            } catch (e) {
              setError(errorMessage(e));
            }
          }}
        >
          Guardar días
        </button>
      </div>
      {saved && !error && <p className="banner banner-ok" role="status">Días guardados.</p>}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </details>
  );
}
