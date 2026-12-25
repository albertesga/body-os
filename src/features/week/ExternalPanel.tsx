import type { ExternalEvent } from "../../ipc/bindings/ExternalEvent";
import { dayLabel, hourText } from "../../shared/dates";
import { UNTITLED } from "./layout";

/** An event of another calendar: only to look at it. */
export function ExternalPanel(props: { event: ExternalEvent; onClose: () => void }) {
  const { event: e } = props;
  return (
    <section className="wk-panel" aria-label="Evento del calendario">
      <header>
        <h2 tabIndex={-1}>{e.title || UNTITLED}</h2>
        <button type="button" className="btn btn-ghost" onClick={props.onClose}>
          Cerrar
        </button>
      </header>
      <p>
        {dayLabel(e.date)}, {e.all_day ? "todo el día" : `de ${hourText(e.start_min)} a ${hourText(e.start_min + e.duration_min)}`}
      </p>
      <p>Calendario: {e.calendar}</p>
      <p className="muted">
        {e.busy ? "Las propuestas de hora lo esquivan. " : "No ocupa sitio en las propuestas de hora. "}Para cambiarlo, abre tu calendario.
      </p>
    </section>
  );
}
