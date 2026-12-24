// Side column while nothing is open: sessions without an hour and time per theme.
import type { PointerEvent } from "react";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { UnplacedSession } from "../../ipc/bindings/UnplacedSession";
import type { WeekPlan } from "../../ipc/bindings/WeekPlan";
import { dayLabel, durationText } from "../../shared/dates";
import { Fold } from "../../shared/Fold";
import { sessionName } from "../../shared/labels";
import { colorVars } from "./palette";

export function WeekSummary(props: {
  plan: WeekPlan;
  onPlace: (s: UnplacedSession) => void;
  onDragStart: (e: PointerEvent, s: UnplacedSession) => void;
  onEditTheme: (t: PlanTheme | null) => void;
  onRestoreTheme: (t: PlanTheme) => void;
}) {
  const { themes, unplaced, minutes } = props.plan;
  const body = themes.find((t) => t.key === "body");
  const of = (id: number) => minutes.find((m) => m.theme_id === id)?.minutes ?? 0;
  const shown = themes.filter((t) => !t.archived || of(t.id) > 0);
  const archived = themes.filter((t) => t.archived);
  return (
    <>
      <section aria-labelledby="wk-unplaced">
        <h2 id="wk-unplaced">{unplaced.length > 0 ? "Por colocar" : "Todo tiene hora"}</h2>
        {unplaced.length > 0 ? (
          <ul className="wk-tray">
            {unplaced.map((s) => (
              <li key={s.calendar_entry_id} style={colorVars(body?.color)} onPointerDown={(e) => props.onDragStart(e, s)}>
                <span>
                  {sessionName(s.title)}
                  <small>
                    {dayLabel(s.date)}, {durationText(s.duration_min)}
                  </small>
                </span>
                <button type="button" onClick={() => props.onPlace(s)} aria-label={`Dar hora a ${sessionName(s.title)}, ${dayLabel(s.date)}`}>
                  Dar hora
                </button>
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted">Pulsa un hueco de la semana para añadir una isla.</p>
        )}
      </section>
      <section aria-labelledby="wk-time">
        <h2 id="wk-time">Tiempo de la semana</h2>
        <ul className="wk-time">
          {shown.map((t) => {
            const m = of(t.id);
            const goal = t.weekly_goal_min;
            return (
              <li key={t.id} style={colorVars(t.color)}>
                <button type="button" onClick={() => props.onEditTheme(t)} aria-label={`Editar el tema ${t.name}`}>
                  <span>{t.name}</span>
                  <span>
                    {goal ? `${durationText(m)} de ${durationText(goal)}` : m > 0 ? durationText(m) : "Nada"}
                  </span>
                </button>
                {goal !== null && (
                  <span className="wk-bar" aria-hidden="true">
                    <i style={{ width: `${Math.min(100, (m / goal) * 100)}%` }} />
                  </span>
                )}
              </li>
            );
          })}
        </ul>
        <button type="button" className="btn-text" onClick={() => props.onEditTheme(null)}>
          Añadir tema
        </button>
        {archived.length > 0 && (
          <Fold summary="Temas archivados">
            <ul className="plain-list">
              {archived.map((t) => (
                <li key={t.id}>
                  <span>{t.name}</span>
                  <button type="button" className="btn small" onClick={() => props.onRestoreTheme(t)} aria-label={`Recuperar el tema ${t.name}`}>
                    Recuperar
                  </button>
                </li>
              ))}
            </ul>
          </Fold>
        )}
      </section>
    </>
  );
}
