import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ReadinessCheck } from "../../ipc/bindings/ReadinessCheck";
import type { ReadinessItem } from "../../ipc/bindings/ReadinessItem";
import { READINESS_ITEMS } from "./labels";

/** Pre-test check before fatiguing tests, inspired by the ACSM screening (Riebe et al. 2015). Valid today only. */
export function ReadinessForm(props: { today: string; stopText: string; onDone: (c: ReadinessCheck) => void }) {
  const [flagged, setFlagged] = useState<ReadinessItem[]>([]);
  const [error, setError] = useState<string>();
  const toggle = (id: ReadinessItem) => setFlagged((f) => (f.includes(id) ? f.filter((x) => x !== id) : [...f, id]));
  const submit = async () => {
    try {
      props.onDone(await api.submitReadinessCheck(props.today, flagged));
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <section className="readiness" aria-labelledby="readiness-title">
      <h3 id="readiness-title">Comprobación previa de hoy</h3>
      <p className="muted small">
        Antes de una prueba máxima. Marca lo que te pase ahora o en los últimos días. Lista inspirada en el cribado del ACSM
        (Riebe et al. 2015), no es el algoritmo completo ni un diagnóstico; vale solo para hoy.
      </p>
      <fieldset className="group">
        <legend>Marca lo que aplique</legend>
        {READINESS_ITEMS.map((i) => (
          <label key={i.id} className="check">
            <input type="checkbox" checked={flagged.includes(i.id)} onChange={() => toggle(i.id)} /> {i.label}
          </label>
        ))}
      </fieldset>
      <p className="banner banner-warn small">{props.stopText}</p>
      <p className="muted small">Lista de señales de parada: sin referencia verificada con localizador.</p>
      {error && <p className="banner banner-error" role="alert">{error}</p>}
      <button type="button" className="btn btn-primary" onClick={() => void submit()}>
        Guardar comprobación
      </button>
    </section>
  );
}
