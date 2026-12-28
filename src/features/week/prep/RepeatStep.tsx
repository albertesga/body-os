// The islands of last week that come back, chosen one by one.
import { useCallback, useState } from "react";
import { api, errorMessage } from "../../../ipc/api";
import type { WeekPlan } from "../../../ipc/bindings/WeekPlan";
import { addDays, dayLabel, durationText, hourText } from "../../../shared/dates";
import { useLoad } from "../../../shared/useLoad";
import { toInput } from "../input";
import { colorVars } from "../palette";
import { repeatable, type Added } from "./prep";

export function RepeatStep(props: { plan: WeekPlan; today: string; change: <T>(job: () => Promise<T>) => Promise<T>; onAdded: (n: number, at?: Added) => void }) {
  const { plan, today } = props;
  const last = useLoad(useCallback(() => api.getWeek(addDays(plan.week_start, -7), today), [plan.week_start, today]));
  const [left, setLeft] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  if (last.error)
    return (
      <p className="banner banner-error" role="alert">
        {last.error}
      </p>
    );
  if (!last.data) return <p className="muted">Cargando…</p>;
  const own = last.data.islands.some((i) => !i.session);
  const offered = repeatable(last.data.islands, plan, today);
  const chosen = offered.filter((i) => !left.includes(i.id));

  const repeat = async () => {
    setBusy(true);
    setError(undefined);
    let saved = 0;
    try {
      await props.change(async () => {
        for (const i of chosen) {
          await api.saveIsland({ ...toInput(i), id: null }, false);
          saved++;
        }
      });
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
    if (saved > 0) props.onAdded(saved, chosen[0]);
  };

  return (
    <>
      {offered.length === 0 ? (
        <p className="muted">{own ? "No queda nada de la semana anterior por repetir." : "La semana anterior no tiene islas que repetir. Sigue con el pádel."}</p>
      ) : (
        <>
          <p className="muted">Quita la marca de lo que esta semana no toca.</p>
          <ul className="prep-picks">
            {offered.map((i) => (
              <li key={i.id} style={colorVars(plan.themes.find((t) => t.id === i.theme_id)?.color)}>
                <label>
                  <input type="checkbox" checked={!left.includes(i.id)} onChange={(e) => setLeft(e.target.checked ? left.filter((x) => x !== i.id) : [...left, i.id])} />
                  <span>
                    {i.title}
                    <small>
                      {dayLabel(i.date)} a las {hourText(i.start_min)}, {durationText(i.duration_min)}
                    </small>
                  </span>
                </label>
              </li>
            ))}
          </ul>
          <button type="button" className="btn btn-primary" disabled={busy || chosen.length === 0} onClick={() => void repeat()}>
            {chosen.length === 1 ? "Repetir 1 isla" : `Repetir ${chosen.length} islas`}
          </button>
        </>
      )}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
