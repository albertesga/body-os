import { useState, type FormEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import { parseNumber } from "../../shared/units";
import { UNIT_LABELS } from "../assessment/labels";

/** Sets or changes the target of one card. Rust validates range, side and date again. */
export function TargetForm(props: { card: MetricCard; today: string; onSaved: () => void; onCancel: () => void }) {
  const { card } = props;
  const current = card.target?.target;
  const toDisplay = (si: number) => (card.display_unit === "cm" ? si * 100 : si);
  const [value, setValue] = useState(current ? String(toDisplay(current.value_si)).replace(".", ",") : "");
  const [due, setDue] = useState(current?.due_date ?? "");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);

  async function submit(e: FormEvent) {
    e.preventDefault();
    const v = parseNumber(value);
    if (v === null || v === undefined) {
      setError("Escribe un número.");
      return;
    }
    setBusy(true);
    try {
      await api.saveMetricTarget(
        {
          kind: card.source === "training" ? "exercise-e1rm" : "assessment",
          ref_id: card.ref_id,
          side: card.side,
          value_si: card.display_unit === "cm" ? v / 100 : v,
          due_date: due || null,
        },
        props.today,
      );
      props.onSaved();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function archive() {
    if (!current) return;
    setBusy(true);
    try {
      await api.archiveMetricTarget(current.id);
      props.onSaved();
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="target-form" onSubmit={(e) => void submit(e)} aria-label={`Objetivo de ${card.name}`}>
      <label>
        Objetivo ({UNIT_LABELS[card.display_unit]})
        <input inputMode="decimal" value={value} onChange={(e) => setValue(e.target.value)} required />
      </label>
      <label>
        Fecha límite (opcional)
        <input type="date" value={due} min={props.today} onChange={(e) => setDue(e.target.value)} />
      </label>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar objetivo
        </button>
        {current && (
          <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void archive()}>
            Quitar objetivo
          </button>
        )}
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
      <p className="muted small">Cambiar el objetivo guarda el anterior en el historial.</p>
    </form>
  );
}
