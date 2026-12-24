// The week that repeats: what goes on each weekday. Every change is saved at once and fills
// the calendar from today; what was changed by hand in a given week stays.
import { useRef, useState } from "react";
import { errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { PatternSlot } from "../../ipc/bindings/PatternSlot";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import type { Weekday } from "../../ipc/bindings/Weekday";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionName, WEEKDAY_OPTIONS } from "../../shared/labels";
import { activityLook, routineLook } from "./activities";
import { AddActivity } from "./AddActivity";
import { DRAG_TYPE, focusAdd } from "./board";

export function TypicalWeek(props: {
  pattern: PatternSlot[];
  strength: number;
  minimum: number;
  routines: RoutineView[];
  byId: ReadonlyMap<string, Exercise>;
  onSave: (slots: PatternSlot[]) => Promise<void>;
}) {
  const { routines } = props;
  /** What is on screen while it is being saved. */
  const [draft, setDraft] = useState<PatternSlot[]>();
  const pattern = draft ?? props.pattern;
  const queue = useRef<Promise<void>>(Promise.resolve());
  const [adding, setAdding] = useState<{ id: Weekday; label: string }>();
  const [over, setOver] = useState<Weekday>();
  const [status, setStatus] = useState<{ error: boolean; text: string }>();
  const routineOf = (s: PatternSlot) => routines.find((r) => r.routine.id === s.routine_id);
  const nameOf = (s: PatternSlot) => (s.kind === "strength" ? sessionName(routineOf(s)?.routine.current.name ?? "Rutina") : (s.title ?? ""));
  const save = async (slots: PatternSlot[]) => {
    setDraft(slots);
    // One at a time and in order: each one saves the whole week.
    const mine = queue.current.catch(() => {}).then(() => props.onSave(slots));
    queue.current = mine;
    try {
      await mine;
      setStatus({ error: false, text: "Guardado." });
    } finally {
      if (queue.current === mine) setDraft(undefined);
    }
  };
  const change = (slots: PatternSlot[]) => void save(slots).catch((e: unknown) => setStatus({ error: true, text: errorMessage(e) }));
  /** The same activity goes once a day: putting it again changes its length. */
  const place = (slots: PatternSlot[], slot: PatternSlot) => [
    ...slots.filter((s) => s.weekday !== slot.weekday || s.kind !== slot.kind || s.routine_id !== slot.routine_id || s.title !== slot.title),
    slot,
  ];
  const unplaced = routines.filter((r) => !pattern.some((s) => s.routine_id === r.routine.id));

  return (
    <>
      <p className={`strength-counter${props.strength < props.minimum ? " below" : ""}`} role="status">
        {props.strength} {props.strength === 1 ? "sesión" : "sesiones"} de fuerza a la semana
        {props.strength < props.minimum && `. Por debajo del mínimo recomendado de ${props.minimum}`}.
      </p>
      <div className="week-grid">
        {WEEKDAY_OPTIONS.map((d) => {
          const slots = pattern.flatMap((s, i) => (s.weekday === d.id ? [{ s, i }] : []));
          return (
            <section
              key={d.id}
              className={`day${over === d.id ? " day-drop" : ""}`}
              aria-label={d.label}
              onDragOver={(ev) => {
                ev.preventDefault();
                setOver(d.id);
              }}
              onDragLeave={() => setOver((x) => (x === d.id ? undefined : x))}
              onDrop={(ev) => {
                ev.preventDefault();
                setOver(undefined);
                const dragged = ev.dataTransfer.getData(DRAG_TYPE);
                const from = Number(dragged);
                const moved = dragged ? pattern[from] : undefined;
                if (moved && moved.weekday !== d.id) change(place(pattern.filter((_, i) => i !== from), { ...moved, weekday: d.id }));
              }}
            >
              <h3 className="day-head">{d.label}</h3>
              {slots.length === 0 ? (
                <p className="day-free muted small">Libre</p>
              ) : (
                <ul className="entries">
                  {slots.map(({ s, i }) => {
                    const look = s.kind === "strength" ? routineLook(routineOf(s)?.routine.current.items ?? [], props.byId) : activityLook(s, props.byId);
                    const name = nameOf(s);
                    return (
                      <li
                        key={i}
                        className="entry"
                        data-zone={look.zone}
                        aria-label={name}
                        draggable
                        onDragStart={(ev) => {
                          ev.dataTransfer.setData(DRAG_TYPE, String(i));
                          ev.dataTransfer.setData("text/plain", String(i));
                          ev.dataTransfer.effectAllowed = "move";
                        }}
                      >
                        <div className="entry-head">
                          <span className="entry-title">{name}</span>
                          <button
                            type="button"
                            className="entry-remove"
                            aria-label={`Quitar ${name} del ${d.label.toLowerCase()}`}
                            onClick={(ev) => {
                              focusAdd(ev.currentTarget);
                              change(pattern.filter((_, j) => j !== i));
                            }}
                          >
                            ×
                          </button>
                        </div>
                        {s.duration_s !== null && <span className="small">{Math.round(s.duration_s / 60)} min</span>}
                        {look.art && <ExerciseArt exercise={look.art} decorative />}
                      </li>
                    );
                  })}
                </ul>
              )}
              <button type="button" className="day-add" aria-label={`Añadir al ${d.label.toLowerCase()}`} onClick={() => setAdding(d)}>
                +
              </button>
            </section>
          );
        })}
      </div>
      <p className={status?.error ? "banner banner-error" : "muted"} role={status?.error ? "alert" : undefined} aria-live="polite">
        {status && <strong>{status.text} </strong>}
        Cada cambio se guarda solo y vale desde hoy. Lo que muevas, cambies o quites en una semana concreta se queda como lo dejes.
      </p>
      {unplaced.length > 0 && <p className="muted">Sin día fijo: {unplaced.map((r) => sessionName(r.routine.current.name)).join(", ")}. Pulsa + en el día que quieras.</p>}
      {adding && (
        <AddActivity
          title={`Añadir a todos los ${plural(adding.label)}`}
          routines={routines}
          byId={props.byId}
          onAdd={async (a) => {
            await save(place(pattern, { weekday: adding.id, ...a }));
            setAdding(undefined);
          }}
          onClose={() => setAdding(undefined)}
        />
      )}
    </>
  );
}

const plural = (day: string) => {
  const d = day.toLowerCase();
  return d.endsWith("s") ? d : `${d}s`;
};
