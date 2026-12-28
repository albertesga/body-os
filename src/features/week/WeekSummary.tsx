// Side column while nothing is open: sessions without an hour and time per theme.
import type { PointerEvent } from "react";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { UnplacedSession } from "../../ipc/bindings/UnplacedSession";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { WeekPlan } from "../../ipc/bindings/WeekPlan";
import { dayLabel, durationText } from "../../shared/dates";
import { Fold } from "../../shared/Fold";
import { isFirstClick } from "../../shared/firstClick";
import { sessionName } from "../../shared/labels";
import { colorVars } from "./palette";
import { StudySummary } from "./WeekStudy";

export function WeekSummary(props: {
  plan: WeekPlan;
  onPlace: (s: UnplacedSession) => void;
  onDragStart: (e: PointerEvent, s: UnplacedSession) => void;
  onPlaceStudy: (b: StudyBlock) => void;
  onDragStudy: (e: PointerEvent, b: StudyBlock) => void;
  onEditTheme: (t: PlanTheme | null) => void;
  onRestoreTheme: (t: PlanTheme) => void;
  /** Part of this week is still to come. */
  canFill: boolean;
  onFillMeals: () => void;
  onOtherMeals: () => void;
  onTemplates: () => void;
  onShareStudy: () => void;
}) {
  const { unplaced, study } = props.plan;
  const waiting = study.blocks.filter((b) => b.start_min === null && b.status === "pending");
  const waits = unplaced.length + waiting.length > 0;
  // What could not be read may have its hour: nothing is claimed about it.
  const unknown = props.plan.meals_status === "failed" || study.status === "failed";
  const empty = props.plan.islands.length === 0 && props.plan.meals.length === 0 && study.blocks.length === 0;
  return (
    <>
      <section aria-labelledby="wk-unplaced">
        <h2 id="wk-unplaced">{waits ? "Por colocar" : unknown ? "Nada por colocar" : empty ? "Nada con hora todavía" : "Todo tiene hora"}</h2>
        {waits ? (
          <Tray plan={props.plan} sessions={unplaced} study={waiting} onPlace={props.onPlace} onDragStart={props.onDragStart} onPlaceStudy={props.onPlaceStudy} onDragStudy={props.onDragStudy} />
        ) : (
          <p className="muted">{empty && !unknown ? "Pulsa un hueco para reservar tiempo a lo que quieras. Tus sesiones, comidas y estudio aparecerán aquí cuando los tengas." : "Pulsa un hueco de la semana para añadir una isla."}</p>
        )}
      </section>
      <Meals plan={props.plan} canFill={props.canFill} onFill={props.onFillMeals} onOther={props.onOtherMeals} onTemplates={props.onTemplates} />
      <StudySummary study={study} canShare={props.canFill} onShare={props.onShareStudy} />
      <ThemeTime plan={props.plan} onEditTheme={props.onEditTheme} onRestoreTheme={props.onRestoreTheme} />
    </>
  );
}

/** What waits for an hour: each one can be dragged to the grid or placed with its button. */
export function Tray(props: {
  plan: WeekPlan;
  sessions: UnplacedSession[];
  study: StudyBlock[];
  onPlace: (s: UnplacedSession) => void;
  onDragStart: (e: PointerEvent, s: UnplacedSession) => void;
  onPlaceStudy: (b: StudyBlock) => void;
  onDragStudy: (e: PointerEvent, b: StudyBlock) => void;
}) {
  const color = (key: "body" | "learn") => colorVars(props.plan.themes.find((t) => t.key === key)?.color);
  return (
    <ul className="wk-tray">
      {props.sessions.map((s) => (
        <li key={s.calendar_entry_id} style={color("body")} onPointerDown={(e) => props.onDragStart(e, s)}>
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
      {props.study.map((b) => (
        <li key={`study-${b.id}`} style={color("learn")} onPointerDown={(e) => props.onDragStudy(e, b)}>
          <span>
            {b.title}
            <small>
              {dayLabel(b.date)}, {durationText(b.duration_min)}
            </small>
          </span>
          <button type="button" onClick={() => props.onPlaceStudy(b)} aria-label={`Dar hora a ${b.title}, ${dayLabel(b.date)}`}>
            Dar hora
          </button>
        </li>
      ))}
    </ul>
  );
}

export function ThemeTime(props: { plan: WeekPlan; onEditTheme: (t: PlanTheme | null) => void; onRestoreTheme: (t: PlanTheme) => void }) {
  const { themes, minutes } = props.plan;
  const of = (id: number) => minutes.find((m) => m.theme_id === id)?.minutes ?? 0;
  const shown = themes.filter((t) => !t.archived || of(t.id) > 0);
  const archived = themes.filter((t) => t.archived);
  return (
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
  );
}

/** Nothing while the food module is not set up. */
export function Meals(props: { plan: WeekPlan; canFill: boolean; onFill: () => void; onOther: () => void; onTemplates: () => void }) {
  const { meals, meals_status } = props.plan;
  if (meals_status === "off") return null;
  const eaten = meals.filter((m) => m.status === "completed").length;
  const wrong = meals.filter((m) => m.status === "planned" && m.blocked_foods.length > 0).length;
  return (
    <section aria-labelledby="wk-meals">
      <h2 id="wk-meals">Comidas</h2>
      {meals_status === "failed" ? (
        <p className="banner banner-warn" role="alert">
          No se han podido leer tus comidas. El resto de la semana está bien.
        </p>
      ) : (
        <>
          <p className="muted">
            {meals.length === 0
              ? "Esta semana no tiene comidas."
              : `${meals.length} ${meals.length === 1 ? "planificada" : "planificadas"}${eaten > 0 ? `, ${eaten} ya ${eaten === 1 ? "comida" : "comidas"}` : ""}.`}
          </p>
          {wrong > 0 && (
            <p className="banner banner-warn" role="note">
              {wrong === 1 ? "Una comida lleva algo que no comes" : `${wrong} comidas llevan algo que no comes`}. Ábrela y cámbiala.
            </p>
          )}
          {props.canFill && (
            <div className="wk-fill">
              <button type="button" className={`btn ${meals.length === 0 ? "btn-primary" : "btn-ghost"}`} onClick={(e) => isFirstClick(e) && props.onFill()}>
                {meals.length === 0 ? "Crear mis comidas" : "Rellenar huecos"}
              </button>
              {meals.some((m) => m.generated && m.status === "planned") && (
                <button type="button" className="btn btn-ghost" onClick={props.onOther}>
                  Otra propuesta
                </button>
              )}
            </div>
          )}
          <button type="button" className="btn-text" onClick={props.onTemplates}>
            Plantillas
          </button>
        </>
      )}
    </section>
  );
}
