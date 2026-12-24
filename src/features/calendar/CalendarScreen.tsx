import { useCallback, useEffect, useMemo, useState, type DragEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { CalendarView } from "../../ipc/bindings/CalendarView";
import type { EntryAction } from "../../ipc/bindings/EntryAction";
import type { EntryKind } from "../../ipc/bindings/EntryKind";
import type { EntryWorkout } from "../../ipc/bindings/EntryWorkout";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineSummary } from "../../ipc/bindings/RoutineSummary";
import { addDays, addMonths, dayLabel, hourText, monthGrid, monthLabel, todayIso, weekStart, weekdayName } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { sessionInText, sessionName } from "../../shared/labels";
import { zoneOf } from "../../shared/zones";
import { ENTRY_KIND_LABELS, STATUS_LABELS } from "../plan/labels";
import { PatternEditor } from "./PatternEditor";

type Mode = "week" | "month";
type Pending = { kind: "update"; id: number; action: EntryAction } | { kind: "delete"; id: number };

const DRAG_TYPE = "application/x-bodyos-entry";

function EntryCard(props: {
  entry: CalendarEntry;
  workout?: EntryWorkout;
  /** Hour given in the week planner, in minutes from midnight. */
  startMin?: number;
  compact?: boolean;
  isToday?: boolean;
  /** Illustrated exercise that represents the session. */
  lead?: Exercise;
  onAction: (id: number, action: EntryAction) => void;
  onDelete: (id: number) => void;
  onStart?: (id: number) => void;
  onOpenWorkout?: (workoutId: number) => void;
}) {
  const e = props.entry;
  const [moving, setMoving] = useState(false);
  const [date, setDate] = useState(e.date);
  // A finished workout locks the entry; any record (also a cancelled one) keeps it.
  const logged = props.workout?.workout_id != null;
  const recorded = props.workout !== undefined;
  const movable = e.status !== "completed" && !logged;
  const name = sessionName(e.title);
  const label = `${ENTRY_KIND_LABELS[e.kind]}: ${name}`;
  const startButton = e.status === "pending" && e.kind === "strength" && props.onStart && (
    <button type="button" className={`btn small${props.isToday ? " btn-on" : " btn-ghost"}`} onClick={() => props.onStart?.(e.id)} aria-label={`Empezar ${label}`}>
      Empezar
    </button>
  );
  return (
    <li
      className={`entry entry-${e.kind} entry-${e.status}`}
      draggable={movable}
      data-zone={props.lead && e.status !== "skipped" ? zoneOf(props.lead) : undefined}
      aria-label={`${name}, ${STATUS_LABELS[e.status].toLowerCase()}`}
      onDragStart={(ev) => {
        ev.dataTransfer.setData(DRAG_TYPE, String(e.id));
        ev.dataTransfer.setData("text/plain", String(e.id));
        ev.dataTransfer.effectAllowed = "move";
      }}
    >
      <div className="entry-head">
        <span className="entry-title">{name}</span>
        {props.compact && props.startMin !== undefined && <span className="small">{hourText(props.startMin)}</span>}
        {!props.compact && (
          <span className="small">
            {[props.startMin !== undefined && hourText(props.startMin), e.kind !== "strength" && ENTRY_KIND_LABELS[e.kind], e.status !== "pending" ? STATUS_LABELS[e.status] : e.planned_duration_s && `${Math.round(e.planned_duration_s / 60)} min`].filter(Boolean).join(", ")}
          </span>
        )}
        {props.workout?.partial && <span className="small">Registro parcial</span>}
      </div>
      {props.lead && !props.compact && <ExerciseArt exercise={props.lead} decorative />}
      {props.isToday && !props.compact && startButton}
      {!props.compact && (
        <details className="entry-more">
          <summary aria-label={`Opciones de ${label}`}>Opciones</summary>
          <div className="entry-actions">
            {!props.isToday && startButton}
            {logged && props.onOpenWorkout && (
              <button type="button" className="btn btn-ghost small" onClick={() => props.onOpenWorkout?.(props.workout?.workout_id ?? 0)} aria-label={`Ver registro de ${label}`}>
                Ver registro
              </button>
            )}
            {e.status === "pending" && e.kind !== "rest" && (
              <button type="button" className="btn btn-ghost small" onClick={() => props.onAction(e.id, { type: "complete" })} aria-label={`Completar ${label}`}>
                Completar
              </button>
            )}
            {e.status === "pending" && e.kind !== "rest" && (
              <button type="button" className="btn btn-ghost small" onClick={() => props.onAction(e.id, { type: "skip" })} aria-label={`Omitir ${label}`}>
                Omitir
              </button>
            )}
            {e.status !== "pending" && !logged && (
              <button type="button" className="btn btn-ghost small" onClick={() => props.onAction(e.id, { type: "reopen" })} aria-label={`Reabrir ${label}`}>
                Reabrir
              </button>
            )}
            {movable && (
              <button type="button" className="btn btn-ghost small" aria-expanded={moving} onClick={() => setMoving(!moving)} aria-label={`Mover ${label}`}>
                Mover
              </button>
            )}
            {movable && !recorded && (
              <button type="button" className="btn btn-ghost small" onClick={() => props.onDelete(e.id)} aria-label={`Borrar ${label}`}>
                Borrar
              </button>
            )}
          </div>
        </details>
      )}
      {moving && (
        <form
          className="move-form"
          onSubmit={(ev) => {
            ev.preventDefault();
            setMoving(false);
            props.onAction(e.id, { type: "move", date });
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

function AddEntryForm(props: { date: string; routines: RoutineSummary[]; onAdd: (e: Parameters<typeof api.addCalendarEntry>[0]) => Promise<void> }) {
  const [date, setDate] = useState(props.date);
  const [kind, setKind] = useState<EntryKind>("sport");
  const [title, setTitle] = useState("Pádel");
  const [routine, setRoutine] = useState<string>("");
  const [minutes, setMinutes] = useState("90");
  return (
    <form
      className="add-entry form-row"
      aria-label="Añadir actividad"
      onSubmit={(ev) => {
        ev.preventDefault();
        void props.onAdd({
          date,
          kind,
          routine_id: kind === "strength" && routine ? Number(routine) : null,
          title: kind === "strength" ? null : title,
          planned_duration_s: minutes ? Math.round(Number(minutes) * 60) : null,
          note: null,
        });
      }}
    >
      <label className="field">
        <span>Fecha</span>
        <input type="date" value={date} onChange={(e) => setDate(e.target.value)} />
      </label>
      <label className="field">
        <span>Tipo</span>
        <select value={kind} onChange={(e) => setKind(e.target.value as EntryKind)}>
          {(Object.keys(ENTRY_KIND_LABELS) as EntryKind[]).map((k) => (
            <option key={k} value={k}>
              {ENTRY_KIND_LABELS[k]}
            </option>
          ))}
        </select>
      </label>
      {kind === "strength" ? (
        <label className="field">
          <span>Rutina</span>
          <select value={routine} onChange={(e) => setRoutine(e.target.value)}>
            <option value="">Elige…</option>
            {props.routines.map((r) => (
              <option key={r.id} value={r.id}>
                {sessionName(r.current.name)}
              </option>
            ))}
          </select>
        </label>
      ) : (
        <label className="field">
          <span>Título</span>
          <input value={title} onChange={(e) => setTitle(e.target.value)} />
        </label>
      )}
      <label className="field">
        <span>Duración (min)</span>
        <input type="number" min={1} max={600} value={minutes} onChange={(e) => setMinutes(e.target.value)} />
      </label>
      <button type="submit" className="btn">
        Añadir
      </button>
    </form>
  );
}

/** Week (or month) of the plan: what goes on each day, with every change one tap away. */
export function CalendarScreen(props: {
  today?: string;
  /** Changes when the sessions change elsewhere in the screen. */
  refreshKey?: number;
  leadOf?: (routineId: number | null) => Exercise | undefined;
  onStartWorkout?: (entryId: number) => void;
  onOpenWorkout?: (workoutId: number) => void;
}) {
  const today = props.today ?? todayIso();
  const [mode, setMode] = useState<Mode>("week");
  const [anchor, setAnchor] = useState(today);
  const [data, setData] = useState<CalendarView>();
  const [routines, setRoutines] = useState<RoutineSummary[]>([]);
  const [error, setError] = useState<string>();
  const [pending, setPending] = useState<{ op: Pending; message: string }>();
  const [altDate, setAltDate] = useState("");
  const [dropTarget, setDropTarget] = useState<string | null>(null);

  const days = useMemo(() => {
    if (mode === "week") {
      const ws = weekStart(anchor);
      return Array.from({ length: 7 }, (_, i) => addDays(ws, i));
    }
    return monthGrid(anchor);
  }, [mode, anchor]);
  const from = days[0] ?? anchor;
  const to = addDays(days[days.length - 1] ?? anchor, 1);

  const load = useCallback(() => {
    api.getCalendar(from, to, today).then(
      (d) => {
        setData(d);
        setError(undefined);
      },
      (e) => setError(errorMessage(e)),
    );
  }, [from, to, today]);

  useEffect(load, [load, props.refreshKey]);
  useEffect(() => {
    api.getPlan().then((p) => setRoutines(p.routines.map((r) => r.routine)), () => setRoutines([]));
  }, [props.refreshKey]);

  const apply = async (op: Pending, confirmed: boolean) => {
    try {
      const r = op.kind === "update" ? await api.updateCalendarEntry(op.id, op.action, confirmed) : await api.deleteCalendarEntry(op.id, confirmed);
      if (r.needs_confirmation) {
        const entryDate = data?.entries.find((e) => e.id === op.id)?.date ?? today;
        setAltDate(addDays(entryDate, 1));
        setPending({ op, message: r.message ?? "" });
      }
      else {
        setPending(undefined);
        load();
      }
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const onDrop = (ev: DragEvent, date: string) => {
    ev.preventDefault();
    setDropTarget(null);
    const id = Number(ev.dataTransfer.getData(DRAG_TYPE) || ev.dataTransfer.getData("text/plain"));
    const entry = data?.entries.find((e) => e.id === id);
    if (entry && entry.date !== date) void apply({ kind: "update", id, action: { type: "move", date } }, false);
  };

  const byDay = useMemo(() => {
    const m = new Map<string, CalendarEntry[]>();
    for (const e of data?.entries ?? []) m.set(e.date, [...(m.get(e.date) ?? []), e]);
    return m;
  }, [data]);
  const weeks = data?.weeks ?? [];
  const thisWeek = weeks.find((w) => w.week_start === weekStart(anchor));
  const next = data?.next_session;

  const dayCell = (d: string, compact: boolean) => {
    const entries = byDay.get(d) ?? [];
    const outside = mode === "month" && d.slice(0, 7) !== anchor.slice(0, 7);
    return (
      <section
        key={d}
        className={`day${d === today ? " day-today" : ""}${outside ? " day-outside" : ""}${dropTarget === d ? " day-drop" : ""}`}
        aria-label={dayLabel(d)}
        onDragOver={(ev) => {
          ev.preventDefault();
          setDropTarget(d);
        }}
        onDragLeave={() => setDropTarget((t) => (t === d ? null : t))}
        onDrop={(ev) => onDrop(ev, d)}
      >
        <h3 className="day-head">{compact ? Number(d.slice(8)) : dayLabel(d)}</h3>
        {entries.length === 0 ? (
          <p className="day-free muted small">Libre</p>
        ) : (
          <ul className="entries">
            {entries.map((e) => (
              <EntryCard
                key={e.id}
                entry={e}
                workout={data?.workouts?.find((w) => w.entry_id === e.id)}
                startMin={data?.hours?.find((h) => h.entry_id === e.id)?.start_min}
                onStart={props.onStartWorkout}
                onOpenWorkout={props.onOpenWorkout}
                compact={compact}
                isToday={d === today}
                lead={e.kind === "strength" ? props.leadOf?.(e.routine_id) : undefined}
                onAction={(id, action) => void apply({ kind: "update", id, action }, false)}
                onDelete={(id) => void apply({ kind: "delete", id }, false)}
              />
            ))}
          </ul>
        )}
      </section>
    );
  };

  return (
    <section className="calendar" aria-label="Calendario">
      <header className="plan-head">
        <div>
          <h1>{mode === "month" ? capitalize(monthLabel(anchor)) : weekStart(anchor) === weekStart(today) ? "Tu semana" : `Semana del ${dayLabel(weekStart(anchor))}`}</h1>
          <p className="lead next-session" aria-live="polite">
            {next ? `La próxima es ${sessionInText(next.title)}, el ${weekdayName(next.date)} ${Number(next.date.slice(8))}.` : "Sin sesiones de fuerza pendientes."}
          </p>
        </div>
        <div className="calendar-toolbar">
          <div className="segmented" role="group" aria-label="Vista">
            <button type="button" aria-pressed={mode === "week"} onClick={() => setMode("week")}>
              Semana
            </button>
            <button type="button" aria-pressed={mode === "month"} onClick={() => setMode("month")}>
              Mes
            </button>
          </div>
          <button type="button" className="icon-btn" aria-label="Anterior" onClick={() => setAnchor(mode === "week" ? addDays(anchor, -7) : addMonths(anchor, -1))}>
            ‹
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => setAnchor(today)}>
            Hoy
          </button>
          <button type="button" className="icon-btn" aria-label="Siguiente" onClick={() => setAnchor(mode === "week" ? addDays(anchor, 7) : addMonths(anchor, 1))}>
            ›
          </button>
        </div>
      </header>

      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {pending && (
        <div className="banner banner-warn confirm" role="alertdialog" aria-label="Confirmar cambio">
          <p>{pending.message}</p>
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" onClick={() => setPending(undefined)}>
              Cancelar
            </button>
            <button type="button" className="btn" onClick={() => void apply(pending.op, true)}>
              Hacerlo igualmente
            </button>
          </div>
          {!(pending.op.kind === "update" && pending.op.action.type === "move") && (
            <form
              className="inline-form"
              aria-label="Mover a otro día"
              onSubmit={(ev) => {
                ev.preventDefault();
                void apply({ kind: "update", id: pending.op.id, action: { type: "move", date: altDate } }, false);
              }}
            >
              <label>
                Otro día
                <input type="date" value={altDate} onChange={(ev) => setAltDate(ev.target.value)} required />
              </label>
              <button type="submit" className="btn btn-primary">
                Moverla a ese día
              </button>
            </form>
          )}
        </div>
      )}

      {mode === "week" && thisWeek && (
        <p className={`strength-counter${thisWeek.below_minimum ? " below" : ""}`} role="status">
          {thisWeek.strength_planned} {thisWeek.strength_planned === 1 ? "sesión" : "sesiones"} de fuerza
          {thisWeek.strength_completed > 0 && `, ${thisWeek.strength_completed} ${thisWeek.strength_completed > 1 ? "hechas" : "hecha"}`}
          {thisWeek.below_minimum && `. Por debajo del mínimo recomendado de ${thisWeek.minimum}`}.
        </p>
      )}

      {mode === "week" ? (
        <div className="week-grid">{days.map((d) => dayCell(d, false))}</div>
      ) : (
        <div className="month-grid">
          {["L", "M", "X", "J", "V", "S", "D"].map((d) => (
            <span key={d} className="month-dow" aria-hidden="true">
              {d}
            </span>
          ))}
          {days.map((d) => dayCell(d, true))}
          <ul className="month-weeks" aria-label="Sesiones de fuerza por semana">
            {weeks.map((w) => (
              <li key={w.week_start} className={w.below_minimum ? "below" : ""}>
                Semana del {Number(w.week_start.slice(8))}: fuerza {w.strength_planned}/{w.minimum}
              </li>
            ))}
          </ul>
        </div>
      )}

      <details className="fold">
        <summary>Añadir pádel, cardio u otra actividad</summary>
        <AddEntryForm
          date={today}
          routines={routines}
          onAdd={async (e) => {
            try {
              await api.addCalendarEntry(e);
              load();
            } catch (err) {
              setError(errorMessage(err));
            }
          }}
        />
      </details>

      {data && (
        <PatternEditor
          pattern={data.pattern}
          routines={routines}
          onSave={async (slots) => {
            await api.saveWeeklyPattern(slots, today);
            load();
          }}
        />
      )}
    </section>
  );
}

const capitalize = (t: string) => t.charAt(0).toUpperCase() + t.slice(1);
