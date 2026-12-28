import { useState } from "react";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { EntryAction } from "../../ipc/bindings/EntryAction";
import type { EntryWorkout } from "../../ipc/bindings/EntryWorkout";
import { dayLabel, hourText } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName } from "../../shared/labels";
import { ENTRY_KIND_LABELS, STATUS_LABELS } from "../plan/labels";
import type { Look } from "./activities";
import { DRAG_TYPE, focusAdd } from "./board";

/** One activity on its day. Starting it (today) and removing it are always at hand; the
 * rest, under "Opciones". */
export function EntryCard(props: {
  entry: CalendarEntry;
  workout?: EntryWorkout;
  /** Hour given in the week planner, in minutes from midnight. */
  startMin?: number;
  compact?: boolean;
  isToday?: boolean;
  look: Look;
  /** Its exercises were changed for this day only. */
  changed?: boolean;
  onAction: (action: EntryAction) => void;
  onDelete: () => void;
  onStart?: () => void;
  onChange?: () => void;
  onRestore?: () => void;
  onOpenWorkout?: (workoutId: number) => void;
  /** Only for padel: its opponents and result. */
  onMatch?: () => void;
}) {
  const e = props.entry;
  const [moving, setMoving] = useState(false);
  const [date, setDate] = useState(e.date);
  // A finished workout locks the entry; any record (also a cancelled one) keeps it.
  const logged = props.workout?.workout_id != null;
  const recorded = props.workout !== undefined;
  const movable = e.status !== "completed" && !logged;
  const pending = e.status === "pending";
  const name = sessionName(e.title);
  const start = pending && e.kind === "strength" && props.onStart && (
    <button type="button" className={`btn small${props.isToday ? " btn-on" : " btn-ghost"}`} onClick={props.onStart} aria-label={`Empezar ${name} del ${dayLabel(e.date)}`}>
      Empezar
    </button>
  );
  const option = (text: string, onClick: () => void, label = `${text} ${name}`) => (
    <button
      type="button"
      className="btn btn-ghost small"
      aria-label={label}
      onClick={(ev) => {
        // Most options go away once used: the focus waits on "Opciones".
        ev.currentTarget.closest("details")?.querySelector("summary")?.focus();
        onClick();
      }}
    >
      {text}
    </button>
  );
  const hour = props.startMin !== undefined && hourText(props.startMin);
  const info = [
    hour,
    e.kind !== "strength" && name !== ENTRY_KIND_LABELS[e.kind] && ENTRY_KIND_LABELS[e.kind],
    !pending ? STATUS_LABELS[e.status] : e.planned_duration_s && `${Math.round(e.planned_duration_s / 60)} min`,
    props.changed && "Cambiada solo este día",
    props.workout?.partial && "Registro parcial",
  ].filter(Boolean);

  return (
    <li
      className={`entry entry-${e.kind} entry-${e.status}`}
      draggable={movable}
      data-zone={e.status !== "skipped" ? props.look.zone : undefined}
      aria-label={`${name}, ${STATUS_LABELS[e.status].toLowerCase()}`}
      onDragStart={(ev) => {
        ev.dataTransfer.setData(DRAG_TYPE, String(e.id));
        ev.dataTransfer.setData("text/plain", String(e.id));
        ev.dataTransfer.effectAllowed = "move";
      }}
    >
      <div className="entry-head">
        <span className="entry-title">{name}</span>
        {props.compact && hour && <span className="small">{hour}</span>}
        {!props.compact && movable && !recorded && (
          <button
            type="button"
            className="entry-remove"
            aria-label={`Quitar ${name} del ${dayLabel(e.date)}`}
            onClick={(ev) => {
              focusAdd(ev.currentTarget);
              props.onDelete();
            }}
          >
            ×
          </button>
        )}
      </div>
      {!props.compact && info.length > 0 && <span className="small">{info.join(", ")}</span>}
      {props.look.art && !props.compact && <ExerciseArt exercise={props.look.art} decorative />}
      {props.isToday && !props.compact && start}
      {!props.compact && (
        <details className="entry-more">
          <summary aria-label={`Opciones de ${name}`}>Opciones</summary>
          <div className="entry-actions">
            {!props.isToday && start}
            {pending && !logged && e.kind === "strength" && props.onChange && option("Ejercicios", props.onChange, `Cambiar los ejercicios de ${name}`)}
            {pending && props.changed && props.onRestore && option("Volver a la rutina", props.onRestore, `Volver a la rutina en ${name}`)}
            {props.onMatch && option("Datos del partido", props.onMatch, `Datos del partido del ${dayLabel(e.date)}`)}
            {logged && props.onOpenWorkout && option("Ver registro", () => props.onOpenWorkout?.(props.workout?.workout_id ?? 0), `Ver registro de ${name}`)}
            {movable && (
              <button type="button" className="btn btn-ghost small" aria-expanded={moving} onClick={() => setMoving(!moving)} aria-label={`Mover ${name}`}>
                Mover
              </button>
            )}
            {pending && e.kind !== "rest" && option("Hecha", () => props.onAction({ type: "complete" }), `Marcar ${name} como hecha`)}
            {pending && e.kind !== "rest" && option("Omitir", () => props.onAction({ type: "skip" }))}
            {!pending && !logged && option("Reabrir", () => props.onAction({ type: "reopen" }))}
          </div>
        </details>
      )}
      {moving && (
        <form
          className="move-form"
          onSubmit={(ev) => {
            ev.preventDefault();
            setMoving(false);
            props.onAction({ type: "move", date });
          }}
        >
          <label>
            Nueva fecha
            <input type="date" value={date} onChange={(ev) => setDate(ev.target.value)} />
          </label>
          <button type="submit" className="btn small">
            Mover aquí
          </button>
        </form>
      )}
    </li>
  );
}
