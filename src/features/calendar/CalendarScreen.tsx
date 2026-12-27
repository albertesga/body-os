// The plan on the calendar: this week, the typical one that repeats, or the month.
import { useCallback, useEffect, useMemo, useRef, useState, type DragEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { CalendarView } from "../../ipc/bindings/CalendarView";
import type { EntryAction } from "../../ipc/bindings/EntryAction";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import type { RoutineView } from "../../ipc/bindings/RoutineView";
import { capitalize } from "../../shared/capitalize";
import { addDays, addMonths, dayLabel, monthGrid, monthLabel, todayIso, weekStart, weekdayName } from "../../shared/dates";
import { sessionInText, sessionName } from "../../shared/labels";
import { useLatest } from "../../shared/useLatest";
import { isPadel } from "../padel/labels";
import { MatchLayer } from "../padel/MatchLayer";
import { RoutineBuilder } from "../plan/RoutineBuilder";
import { activityLook, routineLook, type Activity } from "./activities";
import { AddActivity } from "./AddActivity";
import { DRAG_TYPE } from "./board";
import { EntryCard } from "./EntryCard";
import { TypicalWeek } from "./TypicalWeek";

export type Mode = "week" | "typical" | "month";
type Pending = { kind: "update"; id: number; action: EntryAction } | { kind: "delete"; id: number };

const MODES: { id: Mode; label: string }[] = [
  { id: "week", label: "Semana a semana" },
  { id: "typical", label: "Semana tipo" },
  { id: "month", label: "Mes" },
];

const NO_EXERCISES: ReadonlyMap<string, Exercise> = new Map();

/** What goes on each day, with every change one tap away. */
export function CalendarScreen(props: {
  today?: string;
  /** Changes when the sessions change elsewhere in the screen. */
  refreshKey?: number;
  /** Sent here from elsewhere in the screen: starts in this view with the focus on its title. */
  openIn?: Mode;
  /** The library, to draw each session and to change its exercises. */
  byId?: ReadonlyMap<string, Exercise>;
  /** Something on the calendar, or a routine from it, was changed. */
  onChanged?: () => void;
  onStartWorkout?: (entryId: number) => void;
  onOpenWorkout?: (workoutId: number) => void;
}) {
  const today = props.today ?? todayIso();
  const byId = props.byId ?? NO_EXERCISES;
  const [mode, setMode] = useState<Mode>(props.openIn ?? "week");
  const [anchor, setAnchor] = useState(today);
  const [data, setData] = useState<CalendarView>();
  const [routines, setRoutines] = useState<RoutineView[]>([]);
  const [error, setError] = useState<string>();
  const [pending, setPending] = useState<{ op: Pending; message: string }>();
  const [altDate, setAltDate] = useState("");
  const [adding, setAdding] = useState<string>();
  /** The entry whose match is open. */
  const [match, setMatch] = useState<number>();
  const [changing, setChanging] = useState<CalendarEntry>();
  const [dropTarget, setDropTarget] = useState<string | null>(null);

  const days = useMemo(() => {
    if (mode !== "month") {
      const ws = weekStart(anchor);
      return Array.from({ length: 7 }, (_, i) => addDays(ws, i));
    }
    return monthGrid(anchor);
  }, [mode, anchor]);
  const from = days[0] ?? anchor;
  const to = addDays(days[days.length - 1] ?? anchor, 1);

  const ask = useLatest();
  const load = useCallback(() => {
    const wanted = ask();
    return api.getCalendar(from, to, today).then(
      (d) => {
        if (!wanted()) return;
        setData(d);
        setError(undefined);
      },
      (e) => {
        if (wanted()) setError(errorMessage(e));
      },
    );
  }, [ask, from, to, today]);
  const reload = async () => {
    await load();
    props.onChanged?.();
  };

  useEffect(() => {
    void load();
  }, [load, props.refreshKey]);
  useEffect(() => {
    api.getPlan().then((p) => setRoutines(p.routines), () => setRoutines([]));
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
        await reload();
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

  const title = useRef<HTMLHeadingElement>(null);
  const [sent] = useState(props.openIn !== undefined);
  useEffect(() => {
    if (sent) title.current?.focus();
  }, [sent]);

  const question = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!pending) return;
    const before = document.activeElement as HTMLElement | null;
    question.current?.focus();
    return () => before?.focus();
  }, [pending]);

  const routineOf = (e: CalendarEntry) => routines.find((r) => r.routine.id === e.routine_id);
  const ownItems = (e: CalendarEntry) => data?.changed.find((c) => c.entry_id === e.id)?.items;
  const lookOf = (e: CalendarEntry) => (e.kind === "strength" ? routineLook(ownItems(e) ?? routineOf(e)?.routine.current.items ?? [], byId) : activityLook(e, byId));
  const restore = (id: number) => void api.saveEntryRoutine(id, null).then(reload, (e: unknown) => setError(errorMessage(e)));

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
                look={lookOf(e)}
                compact={compact}
                isToday={d === today}
                changed={ownItems(e) !== undefined}
                onStart={props.onStartWorkout && (() => props.onStartWorkout?.(e.id))}
                onChange={routineOf(e) && byId.size > 0 ? () => setChanging(e) : undefined}
                onRestore={() => restore(e.id)}
                onOpenWorkout={props.onOpenWorkout}
                onMatch={isPadel(e) ? () => setMatch(e.id) : undefined}
                onAction={(action) => void apply({ kind: "update", id: e.id, action }, false)}
                onDelete={() => void apply({ kind: "delete", id: e.id }, false)}
              />
            ))}
          </ul>
        )}
        {!compact && (
          <button type="button" className="day-add" aria-label={`Añadir al ${dayLabel(d)}`} onClick={() => setAdding(d)}>
            +
          </button>
        )}
      </section>
    );
  };

  const add = async (date: string, a: Activity) => {
    await api.addCalendarEntry({ date, kind: a.kind, routine_id: a.routine_id, title: a.title, planned_duration_s: a.duration_s, note: null });
    setAdding(undefined);
    await reload();
  };

  return (
    <section className="calendar" aria-label="Calendario">
      <header className="plan-head">
        <div>
          <h1 ref={title} tabIndex={-1}>{mode === "typical" ? "Tu semana tipo" : mode === "month" ? capitalize(monthLabel(anchor)) : weekStart(anchor) === weekStart(today) ? "Tu plan" : `Semana del ${dayLabel(weekStart(anchor))}`}</h1>
          <p className="lead next-session" aria-live="polite">
            {mode === "typical" ? "Lo que se repite cada semana." : next ? `La próxima es ${sessionInText(next.title)}, el ${weekdayName(next.date)} ${Number(next.date.slice(8))}.` : "Aún no hay ninguna sesión puesta."}
          </p>
        </div>
        <div className="calendar-toolbar">
          <div className="segmented" role="group" aria-label="Vista">
            {MODES.map((m) => (
              <button key={m.id} type="button" aria-pressed={mode === m.id} onClick={() => setMode(m.id)}>
                {m.label}
              </button>
            ))}
          </div>
          {mode !== "typical" && (
            <>
              <button type="button" className="icon-btn" aria-label="Anterior" onClick={() => setAnchor(mode === "week" ? addDays(anchor, -7) : addMonths(anchor, -1))}>
                ‹
              </button>
              <button type="button" className="btn btn-ghost" onClick={() => setAnchor(today)}>
                Hoy
              </button>
              <button type="button" className="icon-btn" aria-label="Siguiente" onClick={() => setAnchor(mode === "week" ? addDays(anchor, 7) : addMonths(anchor, 1))}>
                ›
              </button>
            </>
          )}
        </div>
      </header>

      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {pending && (
        <div ref={question} className="banner banner-warn confirm" role="alertdialog" aria-label="Confirmar cambio" tabIndex={-1}>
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

      {mode === "typical" ? (
        data && (
          <TypicalWeek
            pattern={data.pattern}
            strength={data.pattern_strength}
            minimum={thisWeek?.minimum ?? 2}
            routines={routines}
            byId={byId}
            onSave={async (slots) => {
              await api.saveWeeklyPattern(slots, today);
              await reload();
            }}
          />
        )
      ) : mode === "week" ? (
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

      {match !== undefined && (
        <MatchLayer
          today={today}
          entryId={match}
          onClose={() => setMatch(undefined)}
          onDone={() => {
            setMatch(undefined);
            void reload();
          }}
        />
      )}
      {adding && <AddActivity title={`Añadir al ${dayLabel(adding)}`} routines={routines} byId={byId} onAdd={(a) => add(adding, a)} onClose={() => setAdding(undefined)} />}
      {changing && (
        <ChangeDay
          entry={changing}
          routine={routineOf(changing)}
          items={ownItems(changing)}
          exercises={[...byId.values()]}
          onClose={() => setChanging(undefined)}
          onSaved={() => {
            setChanging(undefined);
            void reload();
          }}
        />
      )}
    </section>
  );
}

/** The exercises of one session: changed for its day only, or in the routine for good. */
function ChangeDay(props: { entry: CalendarEntry; routine?: RoutineView; items?: RoutineItem[]; exercises: Exercise[]; onClose: () => void; onSaved: () => void }) {
  const { entry, routine } = props;
  const name = sessionName(entry.title);
  const [draft] = useState({ name, items: props.items ?? routine?.routine.current.items ?? [], target_duration_s: null });
  if (!routine) return null;
  const current = routine.routine.current;
  return (
    <RoutineBuilder
      title={`${name}, ${dayLabel(entry.date)}`}
      lead="Toca un ejercicio para añadirlo o quitarlo. Al guardar eliges si es solo para este día."
      named={false}
      draft={draft}
      alternatives={new Map(current.items.map((it, i) => [it.exercise_id, routine.alternatives[i] ?? []]))}
      exercises={props.exercises}
      saveLabel="Guardar solo este día"
      onSave={async ({ items }) => {
        await api.saveEntryRoutine(entry.id, items);
        props.onSaved();
      }}
      otherSave={{
        label: "Cambiar la rutina siempre",
        onSave: async ({ items }) => {
          // This day follows the routine again, which gets the change right after.
          if (props.items) await api.saveEntryRoutine(entry.id, null);
          await api.saveRoutineVersion({ routine_id: routine.routine.id, name: current.name, target_duration_s: current.target_duration_s, items, note: null });
          props.onSaved();
        },
      }}
      onClose={props.onClose}
    />
  );
}
