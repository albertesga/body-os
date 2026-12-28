// Sunday afternoon and Monday morning: a way into the preparation of the week, while there is
// something left to place in it.
import { useCallback } from "react";
import { api } from "../../ipc/api";
import { weekTitle } from "../../shared/dates";
import { useLoad } from "../../shared/useLoad";
import { isEmptyWeek, withoutHour } from "../week/prep/prep";

export function PrepNotice(props: { monday: string; today: string; onPrepare: () => void; onDismiss: () => void }) {
  const { monday, today } = props;
  // If it cannot be read, nothing is said: the Semana gives the reason.
  const { data } = useLoad(useCallback(() => api.getWeek(monday, today), [monday, today]));
  if (!data) return null;
  const left = withoutHour(data);
  // What could not be read may have its hour: nothing is claimed about it.
  const unknown = data.meals_status === "failed" || data.study.status === "failed";
  if (left === 0 && (unknown || !isEmptyWeek(data))) return null;
  return (
    <section className="prep-notice" aria-label="Preparar la semana">
      <p>
        <b>{weekTitle(monday)}</b>
        <span>{left === 0 ? "Aún no tiene nada con hora." : left === 1 ? "Queda 1 sesión sin hora." : `Quedan ${left} sesiones sin hora.`}</span>
      </p>
      <button type="button" className="btn btn-primary" onClick={props.onPrepare}>
        Preparar la semana
      </button>
      <button type="button" className="btn-text" onClick={props.onDismiss}>
        Ahora no
      </button>
    </section>
  );
}
