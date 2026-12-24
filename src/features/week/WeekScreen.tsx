// The week by hour: time islands of every theme, with the training sessions among them.
// It only shows and asks; every rule and every saved value comes from Rust.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { AppError } from "../../ipc/bindings/AppError";
import type { IslandInput } from "../../ipc/bindings/IslandInput";
import type { PlanIsland } from "../../ipc/bindings/PlanIsland";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { UnplacedSession } from "../../ipc/bindings/UnplacedSession";
import type { WeekPlan } from "../../ipc/bindings/WeekPlan";
import type { WeekProposal } from "../../ipc/bindings/WeekProposal";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { addDays, weekStart, weekTitle } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { sessionName } from "../../shared/labels";
import { IslandPanel, sameSlot, type Slot } from "./IslandPanel";
import { ProposalPanel } from "./ProposalPanel";
import { clamp, DAY_END, firstMinute, MAX_DURATION, MIN_DURATION, slotAt, snap, STEP } from "./layout";
import { COLOR_IDS } from "./palette";
import { ThemeForm } from "./ThemeForm";
import { WeekGrid, type GridBlock } from "./WeekGrid";
import { WeekSummary } from "./WeekSummary";

const NEW_DURATION = 60;
/** Hour offered to a session when the week has no free slot to suggest. */
const FALLBACK_START = 18 * 60;
const TOAST_MS = 8000;

type Panel =
  | { kind: "island"; id: number }
  | { kind: "draft"; key: number; island: IslandInput; session?: UnplacedSession }
  | { kind: "theme"; id: number | null };
type Preview = Slot & { block: string };
type Toast = { text: string; undo?: () => void };

const toError = (e: unknown): AppError => (isAppError(e) ? e : { kind: "internal", field: null, message: errorMessage(e) });
const islandName = (i: PlanIsland) => (i.session ? sessionName(i.title) : i.title);
const blockId = (id: number) => `island-${id}`;
const toInput = (i: PlanIsland): IslandInput => ({
  id: i.id,
  date: i.date,
  start_min: i.start_min,
  duration_min: i.duration_min,
  theme_id: i.theme_id,
  title: i.session ? null : i.title,
  note: i.note,
  done: i.done,
  calendar_entry_id: i.session?.calendar_entry_id ?? null,
});
const minuteOf = (d: Date) => d.getHours() * 60 + d.getMinutes();

export function WeekScreen(props: { today: string; onStarted: (w: WorkoutView) => void; now?: () => Date }) {
  const { today } = props;
  const [clock] = useState(() => props.now ?? (() => new Date()));
  const [monday, setMonday] = useState(weekStart(today));
  const [data, setData] = useState<WeekPlan>();
  /** Changes on their way to Rust, shown at once. */
  const [local, setLocal] = useState<Record<number, Slot>>({});
  const [nowMin, setNowMin] = useState(() => minuteOf(clock()));
  const [panel, setPanel] = useState<Panel | null>(null);
  /** Hour typed in the open panel and not saved. */
  const [preview, setPreview] = useState<Preview | null>(null);
  /** Hour of what the pointer is carrying. */
  const [carrying, setCarrying] = useState<Preview | null>(null);
  const [proposal, setProposal] = useState<WeekProposal | null>(null);
  const [question, setQuestion] = useState<{ message: string; confirm: () => void } | null>(null);
  const [error, setError] = useState<string>();
  const [toast, setToast] = useState<Toast | null>(null);
  /** Island that takes the focus; a new object each time, so the same one can take it again. */
  const [focus, setFocus] = useState<{ id: string }>();
  /** Times each island was moved on the grid: its open panel takes the hour again. */
  const [moves, setMoves] = useState<Record<number, number>>({});
  const [lastTheme, setLastTheme] = useState<number>();
  const area = useRef<HTMLDivElement>(null);
  const shown = useRef(monday);
  const queue = useRef<Promise<unknown>>(Promise.resolve());
  const waiting = useRef(0);
  const dragged = useRef(false);
  const drafts = useRef(0);
  const stopDrag = useRef<(() => void) | null>(null);
  /** Number of the last reading asked for. A change or a newer reading makes the rest stale. */
  const reading = useRef(0);
  const running = useRef(new Set<string>());

  /** Reads the week on screen, also when it was called from a change made on another one. */
  const load = useCallback(async () => {
    const mine = ++reading.current;
    try {
      const d = await api.getWeek(shown.current, today);
      if (reading.current !== mine) return;
      setData(d);
      setLocal({});
    } catch (e) {
      if (reading.current === mine) setError(errorMessage(e));
    }
  }, [today]);
  useEffect(() => {
    shown.current = monday;
    void load();
  }, [monday, load]);
  useEffect(() => {
    const t = setInterval(() => setNowMin(minuteOf(clock())), 30_000);
    return () => clearInterval(t);
  }, [clock]);
  useEffect(() => {
    if (!toast) return;
    const t = setTimeout(() => setToast(null), TOAST_MS);
    return () => clearTimeout(t);
  }, [toast]);
  useEffect(() => () => stopDrag.current?.(), []);

  /** Runs changes one after another and reads the week again after the last one. */
  const change = async <T,>(job: () => Promise<T>): Promise<T> => {
    waiting.current++;
    reading.current++;
    const run = queue.current.then(job);
    queue.current = run.catch(() => undefined);
    try {
      return await run;
    } finally {
      waiting.current--;
      if (waiting.current === 0) await load();
    }
  };

  /** Ignores a second press of the same button while the first one is on its way. */
  const once = async (key: string, job: () => Promise<void>) => {
    if (running.current.has(key)) return;
    running.current.add(key);
    try {
      await job();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      running.current.delete(key);
    }
  };

  const openWeek = (to: string) => {
    setMonday(to);
    setPanel(null);
    setPreview(null);
    setProposal(null);
    setQuestion(null);
    setError(undefined);
  };
  const close = () => {
    setPanel(null);
    setPreview(null);
  };
  const openIsland = (id: number) => {
    setProposal(null);
    if (panel?.kind === "island" && panel.id === id) return;
    setPreview(null);
    setPanel({ kind: "island", id });
  };
  const countMove = (id: number) => setMoves((m) => ({ ...m, [id]: (m[id] ?? 0) + 1 }));

  /** Saves an island. Resolves to its error; a question is shown apart. Changes made on the
   * grid leave the panel as it was, with whatever is being typed. */
  const save = async (input: IslandInput, confirmed = false, onGrid = false): Promise<AppError | undefined> => {
    setError(undefined);
    setQuestion(null);
    try {
      const r = await change(() => api.saveIsland(input, confirmed));
      if (r.needs_confirmation) {
        if (onGrid && input.id !== null) countMove(input.id);
        setQuestion({
          message: r.message ?? "",
          confirm: () => void save(input, true, onGrid).then((e) => e && setError(e.message)),
        });
        return undefined;
      }
      if (r.island) {
        setLastTheme(r.island.theme_id);
        if (!onGrid) setFocus({ id: blockId(r.island.id) });
      }
      if (!onGrid) close();
      return undefined;
    } catch (e) {
      return toError(e);
    }
  };
  /** A change made on the grid: its error goes on top of the week. An open panel takes the
   * new hour, also over one typed there and not saved. */
  const moveTo = (i: PlanIsland, s: Slot) => {
    countMove(i.id);
    setPreview((p) => (p?.block === blockId(i.id) ? null : p));
    setLocal((l) => ({ ...l, [i.id]: s }));
    // Moving a block reorders the page, and the browser drops the focus of what it moves.
    setFocus({ id: blockId(i.id) });
    void save({ ...toInput(i), ...s }, false, true).then((e) => e && setError(e.message));
  };

  const remove = (i: PlanIsland) =>
    once(`remove-${i.id}`, async () => {
      setError(undefined);
      await change(() => api.deleteIsland(i.id));
      if (panel?.kind === "island" && panel.id === i.id) close();
      const undone: Toast = {
        text: i.session ? `${islandName(i)} se queda sin hora` : `«${i.title}» quitada`,
        undo: () =>
          void save({ ...toInput(i), id: null }, false, true).then((e) => {
            if (!e) return;
            setError(e.message);
            setToast(undone);
          }),
      };
      setToast(undone);
    });

  const plan = data?.week_start === monday ? data : undefined;
  const islands = (plan?.islands ?? []).map((i) => ({ ...i, ...local[i.id] }));
  /** Where the grid draws an island: also while it is dragged or edited in the panel. */
  const slotOf = (i: PlanIsland): Slot => {
    const { date, start_min, duration_min } = [carrying, preview].find((p) => p?.block === blockId(i.id)) ?? i;
    return { date, start_min, duration_min };
  };
  const themes = plan?.themes ?? [];
  const themeOf = (id: number) => themes.find((t) => t.id === id);
  const active = themes.filter((t) => !t.archived);
  const defaultTheme = active.find((t) => t.id === lastTheme && t.key !== "body") ?? active.find((t) => t.key !== "body") ?? active[0];

  const draft = (slot: Slot, session?: UnplacedSession) => {
    const theme = session ? themes.find((t) => t.key === "body") : defaultTheme;
    if (!theme) return;
    setProposal(null);
    setPreview(null);
    setPanel({
      kind: "draft",
      key: ++drafts.current,
      session,
      island: { id: null, ...slot, theme_id: theme.id, title: session ? null : "", note: null, done: false, calendar_entry_id: session?.calendar_entry_id ?? null },
    });
  };
  const newIsland = () => {
    const here = weekStart(today) === monday;
    const next = Math.ceil((nowMin + 1) / 60) * 60;
    draft({ date: here ? today : monday, start_min: here ? clamp(next, 6 * 60, DAY_END - NEW_DURATION) : 9 * 60, duration_min: NEW_DURATION });
  };
  const place = async (s: UnplacedSession) => {
    // The same free slot the whole-week proposal would give it.
    const all = await api.proposeWeek(monday, today, nowMin).catch(() => null);
    if (shown.current !== monday) return;
    const p = all?.placed.find((x) => x.calendar_entry_id === s.calendar_entry_id);
    draft(p ? { date: p.date, start_min: p.start_min, duration_min: p.duration_min } : { date: s.date, start_min: FALLBACK_START, duration_min: s.duration_min }, s);
  };

  const propose = async () => {
    setError(undefined);
    close();
    try {
      const p = await api.proposeWeek(monday, today, nowMin);
      if (shown.current === monday) setProposal(p);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const accept = (p: WeekProposal) =>
    once("accept", async () => {
      try {
        await change(() => api.applyWeekProposal(p.placed));
        setToast({ text: p.placed.length === 1 ? "1 sesión con hora" : `${p.placed.length} sesiones con hora` });
      } finally {
        setProposal(null);
      }
    });
  const copy = () =>
    once("copy", async () => {
      setError(undefined);
      const n = await change(() => api.copyWeek(monday));
      if (n > 0) openWeek(addDays(monday, 7));
      setToast({ text: n === 0 ? "No hay islas nuevas que copiar" : n === 1 ? "1 isla copiada a esta semana" : `${n} islas copiadas a esta semana` });
    });

  const setStatus = async (entryId: number, type: "complete" | "reopen") => {
    setError(undefined);
    try {
      await change(() => api.updateCalendarEntry(entryId, { type }, false));
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const start = async (entry_id: number) => {
    setError(undefined);
    try {
      props.onStarted(await api.startWorkout({ type: "calendar_entry", entry_id }, today));
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  const saveTheme = async (input: Parameters<typeof api.saveTheme>[0]) => {
    try {
      const t = await change(() => api.saveTheme(input));
      if (input.id === null) setLastTheme(t.id);
      close();
      return undefined;
    } catch (e) {
      return toError(e);
    }
  };
  const archive = async (t: PlanTheme, archived: boolean) => {
    setError(undefined);
    try {
      await change(() => api.setThemeArchived(t.id, archived));
      close();
    } catch (e) {
      setError(errorMessage(e));
    }
  };

  // A drag never goes above the first hour shown, so the grid does not move under it.
  const from = firstMinute([...islands, ...[carrying, preview].filter((p) => p !== null), ...(panel?.kind === "draft" ? [panel.island] : [])]);

  /** Follows the pointer from the press to the release; `at` turns a point into a slot. */
  const drag = (e: PointerEvent, block: string, at: (x: number, y: number) => Slot | null, drop: (s: Slot) => void) => {
    if (e.button !== 0) return;
    stopDrag.current?.();
    dragged.current = false;
    const [x0, y0] = [e.clientX, e.clientY];
    let last: Slot | null = null;
    const move = (ev: globalThis.PointerEvent) => {
      if (!dragged.current && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return;
      dragged.current = true;
      last = at(ev.clientX, ev.clientY);
      setCarrying(last && { block, ...last });
    };
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", cancel);
      window.removeEventListener("keydown", key);
      stopDrag.current = null;
      setCarrying(null);
      // The click that follows the release must not open anything.
      setTimeout(() => (dragged.current = false));
    };
    const up = () => {
      const done = dragged.current ? last : null;
      stop();
      if (done) drop(done);
    };
    const cancel = () => stop();
    const key = (ev: globalThis.KeyboardEvent) => ev.key === "Escape" && stop();
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", cancel);
    window.addEventListener("keydown", key);
    stopDrag.current = stop;
  };
  const point = (x: number, y: number) => (area.current ? slotAt(x, y, area.current.getBoundingClientRect(), from) : null);
  const dragIsland = (e: PointerEvent, b: GridBlock, kind: "move" | "resize") => {
    const i = islands.find((x) => blockId(x.id) === b.id);
    const grab = point(e.clientX, e.clientY);
    if (!i || !grab) return;
    const slot = slotOf(i);
    drag(
      e,
      b.id,
      (x, y) => {
        const p = point(x, y);
        if (!p) return null;
        if (kind === "resize") return { ...slot, duration_min: clamp(snap(p.min - slot.start_min), MIN_DURATION, Math.min(MAX_DURATION, DAY_END - slot.start_min)) };
        return { ...slot, date: addDays(monday, p.day), start_min: clamp(snap(p.min - (grab.min - slot.start_min)), from, DAY_END - slot.duration_min) };
      },
      (s) => {
        if (!sameSlot(s, slot)) moveTo(i, s);
      },
    );
  };
  const dragSession = (e: PointerEvent, s: UnplacedSession) => {
    const body = themes.find((t) => t.key === "body");
    if (!body || (e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    drag(
      e,
      `session-${s.calendar_entry_id}`,
      (x, y) => {
        const p = point(x, y);
        return p && { date: addDays(monday, p.day), start_min: clamp(snap(p.min), from, DAY_END - s.duration_min), duration_min: s.duration_min };
      },
      (slot) =>
        void save({ id: null, ...slot, theme_id: body.id, title: null, note: null, done: false, calendar_entry_id: s.calendar_entry_id }).then((err) => err && setError(err.message)),
    );
  };

  const onKey = (e: KeyboardEvent, b: GridBlock) => {
    const i = islands.find((x) => blockId(x.id) === b.id);
    if (!i || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      openIsland(i.id);
      return;
    }
    if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      void remove(i);
      return;
    }
    const [days, minutes] = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -STEP], ArrowDown: [0, STEP] } as Record<string, [number, number]>)[e.key] ?? [0, 0];
    if (!days && !minutes) return;
    e.preventDefault();
    if (!b.movable) return;
    const was = slotOf(i);
    const slot = { ...was };
    if (e.shiftKey && minutes) slot.duration_min = clamp(was.duration_min + minutes, MIN_DURATION, Math.min(MAX_DURATION, DAY_END - was.start_min));
    else {
      const to = addDays(was.date, days);
      if (to >= monday && to < addDays(monday, 7)) slot.date = to;
      slot.start_min = clamp(was.start_min + minutes, 0, DAY_END - was.duration_min);
    }
    if (!sameSlot(slot, was)) moveTo(i, slot);
  };

  const blocks: GridBlock[] = islands.map((i) => {
    const id = blockId(i.id);
    return {
      id,
      ...slotOf(i),
      title: islandName(i),
      color: themeOf(i.theme_id)?.color,
      kind: "island",
      state: i.done ? "done" : i.session?.status === "skipped" ? "skipped" : undefined,
      selected: panel?.kind === "island" && panel.id === i.id,
      movable: i.session?.movable ?? true,
    };
  });
  if (panel?.kind === "draft") {
    const at = preview?.block === "draft" ? preview : panel.island;
    blocks.push({
      id: "draft",
      date: at.date,
      start_min: at.start_min,
      duration_min: at.duration_min,
      title: panel.session ? sessionName(panel.session.title) : "Nueva isla",
      color: themeOf(panel.island.theme_id)?.color,
      kind: "draft",
      movable: false,
    });
  }
  const carried = carrying && plan?.unplaced.find((s) => carrying.block === `session-${s.calendar_entry_id}`);
  const bodyColor = themes.find((t) => t.key === "body")?.color;
  if (carrying && carried)
    blocks.push({ id: carrying.block, date: carrying.date, start_min: carrying.start_min, duration_min: carrying.duration_min, title: sessionName(carried.title), color: bodyColor, kind: "draft", movable: false });
  for (const p of proposal?.placed ?? [])
    blocks.push({ id: `proposal-${p.calendar_entry_id}`, date: p.date, start_min: p.start_min, duration_min: p.duration_min, title: sessionName(p.title), color: bodyColor, kind: "proposal", movable: false });

  const open = panel?.kind === "island" ? islands.find((i) => i.id === panel.id) : undefined;
  const edited = panel?.kind === "theme" ? themeOf(panel.id ?? -1) : undefined;
  const freeColor = COLOR_IDS.find((c) => !themes.some((t) => t.color === c)) ?? "ink";

  return (
    <main
      className="week"
      onKeyDown={(e) => {
        // During a drag, Escape only drops what is being carried.
        if (e.key === "Escape" && !stopDrag.current && (panel || proposal)) {
          close();
          setProposal(null);
        }
      }}
    >
      <header className="wk-head">
        <h1>{weekTitle(monday)}</h1>
        <div className="row">
          <button type="button" className="btn btn-ghost" aria-label="Semana anterior" onClick={() => openWeek(addDays(monday, -7))}>
            ‹
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => openWeek(weekStart(today))}>
            Esta semana
          </button>
          <button type="button" className="btn btn-ghost" aria-label="Semana siguiente" onClick={() => openWeek(addDays(monday, 7))}>
            ›
          </button>
          <span className="wk-gap" />
          <button type="button" className="btn btn-ghost" disabled={!islands.some((i) => !i.session)} onClick={(e) => isFirstClick(e) && void copy()}>
            Copiar a la próxima
          </button>
          <button type="button" className="btn btn-ghost" disabled={!plan?.unplaced.length} onClick={() => void propose()}>
            Proponer horas
          </button>
          <button type="button" className="btn btn-primary" disabled={!plan} onClick={newIsland}>
            Nueva isla
          </button>
        </div>
      </header>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {question && (
        <div className="banner banner-warn confirm" role="alertdialog" aria-label="Confirmar cambio">
          <p>{question.message}</p>
          <div className="sheet-actions">
            <button type="button" className="btn btn-ghost" autoFocus onClick={() => setQuestion(null)}>
              Cancelar
            </button>
            <button type="button" className="btn" onClick={question.confirm}>
              Hacerlo igualmente
            </button>
          </div>
        </div>
      )}
      <div className="wk-main">
        <WeekGrid
          weekStart={monday}
          today={today}
          nowMin={nowMin}
          from={from}
          ready={plan !== undefined}
          blocks={blocks}
          focus={focus}
          areaRef={area}
          onSelect={(b) => {
            if (dragged.current) return;
            const i = islands.find((x) => blockId(x.id) === b.id);
            if (i) openIsland(i.id);
          }}
          onEmpty={(day, min) => {
            if (dragged.current || !plan) return;
            draft({ date: addDays(monday, day), start_min: clamp(Math.floor(min / 30) * 30, 0, DAY_END - NEW_DURATION), duration_min: NEW_DURATION });
          }}
          onDragStart={dragIsland}
          onKey={onKey}
        />
        <aside className="wk-side" aria-label="Detalle de la semana">
          {!plan ? (
            <p className="muted">Cargando…</p>
          ) : proposal ? (
            <ProposalPanel proposal={proposal} onAccept={() => void accept(proposal)} onCancel={() => setProposal(null)} />
          ) : panel?.kind === "draft" ? (
            <IslandPanel
              key={`draft-${panel.key}`}
              island={panel.island}
              sessionTitle={panel.session && sessionName(panel.session.title)}
              themes={themes}
              onSlot={(s) => setPreview({ block: "draft", ...s })}
              onSave={save}
              onClose={close}
            />
          ) : open ? (
            <IslandPanel
              key={open.id}
              island={toInput(open)}
              moves={moves[open.id]}
              sessionTitle={islandName(open)}
              session={open.session}
              themes={themes}
              onSlot={(s) => setPreview({ block: blockId(open.id), ...s })}
              onSave={save}
              onRemove={() => void remove(open)}
              onClose={() => {
                close();
                setFocus({ id: blockId(open.id) });
              }}
              onStart={open.session?.kind === "strength" && open.session.status === "pending" && open.session.movable ? () => void start(open.session?.calendar_entry_id ?? 0) : undefined}
              onStatus={open.session ? (to) => void setStatus(open.session?.calendar_entry_id ?? 0, to) : undefined}
            />
          ) : panel?.kind === "theme" ? (
            <ThemeForm
              key={panel.id ?? "new"}
              theme={edited}
              suggested={freeColor}
              onSave={saveTheme}
              onArchive={edited && !edited.archived ? () => void archive(edited, true) : undefined}
              onClose={close}
            />
          ) : (
            <WeekSummary
              plan={{ ...plan, islands }}
              onPlace={(s) => void place(s)}
              onDragStart={dragSession}
              onEditTheme={(t) => setPanel({ kind: "theme", id: t?.id ?? null })}
              onRestoreTheme={(t) => void archive(t, false)}
            />
          )}
        </aside>
      </div>
      <div className="wk-toast" role="status">
        {toast && (
          <p>
            {toast.text}
            {toast.undo && (
              <button
                type="button"
                onClick={() => {
                  toast.undo?.();
                  setToast(null);
                }}
              >
                Deshacer
              </button>
            )}
          </p>
        )}
      </div>
    </main>
  );
}
