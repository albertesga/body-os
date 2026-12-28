// The week by hour: time islands of every theme, with the training sessions among them.
// It only shows and asks; every rule and every saved value comes from Rust.
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { api, errorMessage, isAppError } from "../../ipc/api";
import type { AppError } from "../../ipc/bindings/AppError";
import type { IslandInput } from "../../ipc/bindings/IslandInput";
import type { PlanIsland } from "../../ipc/bindings/PlanIsland";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { ProposedStudy } from "../../ipc/bindings/ProposedStudy";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { StudyProposal } from "../../ipc/bindings/StudyProposal";
import type { StudyStatus } from "../../ipc/bindings/StudyStatus";
import type { UnplacedSession } from "../../ipc/bindings/UnplacedSession";
import type { WeekPlan } from "../../ipc/bindings/WeekPlan";
import type { WeekProposal } from "../../ipc/bindings/WeekProposal";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { addDays, weekStart, weekTitle } from "../../shared/dates";
import { isFirstClick } from "../../shared/firstClick";
import { sessionName } from "../../shared/labels";
import type { CookTarget } from "../food/CookLayer";
import { dishInText, filledText } from "../food/labels";
import { MealOptionsLayer } from "../food/MealOptionsLayer";
import { loggedText, MealLogLayer } from "../food/log/MealLogLayer";
import { RepeatLayer } from "../food/week/RepeatLayer";
import { TemplatesLayer } from "../food/week/TemplatesLayer";
import { isWorkshop, longestFor } from "../learn/labels";
import type { StudyTarget } from "../learn/session/SessionLayer";
import { PrepSteps, type SetUp } from "./prep/PrepSteps";
import { prepWeek, STEPS, waitingStudy, type Step } from "./prep/prep";
import { isPadel } from "../padel/labels";
import { MatchLayer } from "../padel/MatchLayer";
import { useRefresh } from "../learn/useRefresh";
import { useLoad } from "../../shared/useLoad";
import { ExternalPanel } from "./ExternalPanel";
import { toInput } from "./input";
import { IslandPanel, sameSlot, type Slot } from "./IslandPanel";
import { ProposalPanel } from "./ProposalPanel";
import { clamp, DAY_END, externalBlock, firstMinute, MAX_DURATION, MIN_DURATION, MIN_STUDY, slotAt, snap, STEP, UNTITLED } from "./layout";
import { MealPanel } from "./MealPanel";
import { freeColor, newThemeColor } from "./readyThemes";
import { StudyPanel } from "./StudyPanel";
import { ThemeForm } from "./ThemeForm";
import { WeekGrid, type GridBlock } from "./WeekGrid";
import { StudyProposalPanel, StudySummary } from "./WeekStudy";
import { Meals, ThemeTime, Tray, WeekSummary } from "./WeekSummary";

const NEW_DURATION = 60;
/** Hour offered to a session when the week has no free slot to suggest. */
const FALLBACK_START = 18 * 60;
const FALLBACK_STUDY = 19 * 60;
/** Minutes that a study session grows or shrinks each time. */
const STUDY_STEP = 5;
const TOAST_MS = 8000;

type Panel =
  | { kind: "island"; id: number }
  | { kind: "draft"; key: number; island: IslandInput; session?: UnplacedSession }
  | { kind: "meal"; id: number }
  /** `offered`: hour for a session that is waiting for one. */
  | { kind: "study"; id: number; offered?: number }
  | { kind: "external"; key: string }
  | { kind: "theme"; id: number | null };
type Preview = Slot & { block: string };
type Toast = { text: string; undo?: () => void };

const toError = (e: unknown): AppError => (isAppError(e) ? e : { kind: "internal", field: null, message: errorMessage(e) });
const islandName = (i: PlanIsland) => (i.session ? sessionName(i.title) : i.title);
const blockId = (id: number) => `island-${id}`;
const mealBlock = (id: number) => `meal-${id}`;
const studyBlock = (id: number) => `study-${id}`;
const hasHour = (b: StudyBlock): b is StudyBlock & { start_min: number } => b.start_min !== null;
const minuteOf = (d: Date) => d.getHours() * 60 + d.getMinutes();

export function WeekScreen(props: {
  today: string;
  /** Week to open; the current one if it is left out. */
  monday?: string;
  /** The week is being prepared step by step: other header and other side column. */
  prep?: { onDone: (monday: string) => void; onSetUp: (what: SetUp) => void };
  onPrepare?: (monday: string) => void;
  onStarted: (w: WorkoutView) => void;
  onCook: (t: CookTarget) => void;
  onStudy: (t: StudyTarget) => void;
  onOpenCalendar?: () => void;
  refresh?: number;
  now?: () => Date;
}) {
  const { today, prep } = props;
  const [clock] = useState(() => props.now ?? (() => new Date()));
  const [monday, setMonday] = useState(props.monday ?? weekStart(today));
  /** What the preparation has just added. */
  const [reveal, setReveal] = useState<{ date: string; start_min: number }>();
  const [step, setStep] = useState<Step>("repeat");
  const [data, setData] = useState<WeekPlan>();
  /** Changes on their way to Rust, shown at once, by block. */
  const [local, setLocal] = useState<Record<string, Slot>>({});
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
  /** Meal whose recipe is being changed. */
  const [changing, setChanging] = useState<PlannedMeal>();
  /** Meal being logged in another way, or corrected. */
  const [adjusting, setAdjusting] = useState<PlannedMeal>();
  const [repeating, setRepeating] = useState<PlannedMeal>();
  /** The entry whose match is open. */
  const [match, setMatch] = useState<number>();
  const [templates, setTemplates] = useState(false);
  /** Last failure of a button of the meal panel. */
  const [mealError, setMealError] = useState<string>();
  const [mealBusy, setMealBusy] = useState(false);
  const [studyError, setStudyError] = useState<string>();
  const [studyBusy, setStudyBusy] = useState(false);
  /** Study to share out, before anything is saved. */
  const [sharing, setSharing] = useState<StudyProposal | null>(null);
  const calendarSync = useLoad(api.getCalendarSync);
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
  useRefresh(props.refresh ?? 0, load);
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
    dropProposals();
    setQuestion(null);
    setError(undefined);
  };
  const dropProposals = () => {
    setProposal(null);
    setSharing(null);
  };
  const close = () => {
    setPanel(null);
    setPreview(null);
    setMealError(undefined);
    setStudyError(undefined);
  };
  const openIsland = (id: number) => {
    dropProposals();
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
    setLocal((l) => ({ ...l, [blockId(i.id)]: s }));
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

  const openMeal = (id: number) => {
    dropProposals();
    if (panel?.kind === "meal" && panel.id === id) return;
    setPreview(null);
    setMealError(undefined);
    setPanel({ kind: "meal", id });
  };
  /** Another day or hour for a meal: its recipe and its servings stay. */
  const moveMeal = async (m: PlannedMeal, s: Slot): Promise<AppError | undefined> => {
    setError(undefined);
    setPreview((p) => (p?.block === mealBlock(m.id) ? null : p));
    setLocal((l) => ({ ...l, [mealBlock(m.id)]: s }));
    setFocus({ id: mealBlock(m.id) });
    try {
      await change(() => api.moveMeal(m.id, s.date, s.start_min));
      return undefined;
    } catch (e) {
      return toError(e);
    }
  };
  /** A button of the meal panel: its error stays beside it. */
  const onMeal = async (job: () => Promise<unknown>) => {
    setMealBusy(true);
    setMealError(undefined);
    try {
      await change(job);
    } catch (e) {
      setMealError(errorMessage(e));
    }
    setMealBusy(false);
  };
  const removeMeal = (m: PlannedMeal): void => {
    setQuestion(null);
    void once(`remove-meal-${m.id}`, async () => {
      setError(undefined);
      await change(() => api.removeMeal(m.id));
      if (panel?.kind === "meal" && panel.id === m.id) close();
      const undone: Toast = {
        text: `«${m.name}» quitada`,
        undo: () =>
          void change(() => api.restoreMeal(m.id)).catch((e) => {
            setError(errorMessage(e));
            setToast(undone);
          }),
      };
      setToast(undone);
    });
  };
  const fillMeals = (replace: boolean) =>
    once("fill-meals", async () => {
      setError(undefined);
      setQuestion(null);
      const r = await change(() => api.fillMealWeek(monday, today, replace));
      setToast({ text: filledText(r) });
    });

  const openExternal = (key: string) => {
    dropProposals();
    setPreview(null);
    setPanel({ kind: "external", key });
  };
  const openStudy = (id: number, offered?: number) => {
    dropProposals();
    if (panel?.kind === "study" && panel.id === id) return;
    setPreview(null);
    setStudyError(undefined);
    setPanel({ kind: "study", id, offered });
  };
  /** Another slot for a study session, or its first hour. */
  const moveStudy = async (b: StudyBlock, s: Slot): Promise<AppError | undefined> => {
    setError(undefined);
    setPreview((p) => (p?.block === studyBlock(b.id) ? null : p));
    setLocal((l) => ({ ...l, [studyBlock(b.id)]: s }));
    setFocus({ id: studyBlock(b.id) });
    try {
      await change(() => api.saveStudyBlock({ id: b.id, domain_id: b.domain_id, ...s }));
      return undefined;
    } catch (e) {
      return toError(e);
    }
  };
  const newStudy = async (domain_id: string, s: Slot): Promise<AppError | undefined> => {
    setError(undefined);
    try {
      const b = await change(() => api.saveStudyBlock({ id: null, domain_id, ...s }));
      setFocus({ id: studyBlock(b.id) });
      close();
      return undefined;
    } catch (e) {
      return toError(e);
    }
  };
  /** A button of the study panel: its error stays beside it. */
  const onStudyStatus = async (b: StudyBlock, to: StudyStatus) => {
    setStudyBusy(true);
    setStudyError(undefined);
    try {
      await change(() => api.setStudyStatus(b.id, to));
    } catch (e) {
      setStudyError(errorMessage(e));
    }
    setStudyBusy(false);
  };
  const removeStudy = (b: StudyBlock) =>
    once(`remove-study-${b.id}`, async () => {
      setError(undefined);
      await change(() => api.setStudyStatus(b.id, "removed"));
      if (panel?.kind === "study" && panel.id === b.id) close();
      const undone: Toast = {
        text: `«${b.title}» quitada`,
        undo: () =>
          void change(() => api.setStudyStatus(b.id, b.status)).catch((e) => {
            setError(errorMessage(e));
            setToast(undone);
          }),
      };
      setToast(undone);
    });
  const placeStudy = async (b: StudyBlock) => {
    // The same free slot that sharing out the whole week would give it.
    const all = await api.proposeStudyWeek(monday, today, nowMin).catch(() => null);
    if (shown.current !== monday) return;
    openStudy(b.id, all?.placed.find((p) => p.id === b.id)?.start_min ?? FALLBACK_STUDY);
  };
  const shareStudy = async () => {
    setError(undefined);
    close();
    setProposal(null);
    try {
      const p = await api.proposeStudyWeek(monday, today, nowMin);
      if (shown.current !== monday) return;
      if (p.placed.length === 0 && p.full_days.length === 0) setToast({ text: "El estudio de esta semana ya está repartido" });
      else setSharing(p);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const acceptStudy = (p: StudyProposal) =>
    once("accept-study", async () => {
      const saved: { id: number; from: ProposedStudy }[] = [];
      try {
        await change(async () => {
          for (const from of p.placed) {
            const { domain_id, date, start_min, duration_min } = from;
            saved.push({ id: (await api.saveStudyBlock({ id: from.id, domain_id, date, start_min, duration_min })).id, from });
          }
        });
      } finally {
        setSharing(null);
        if (saved.length > 0) {
          const undone: Toast = {
            text: saved.length === 1 ? "1 sesión de estudio con hora" : `${saved.length} sesiones de estudio con hora`,
            undo: () =>
              void change(async () => {
                for (const { id, from } of saved) {
                  if (from.id === null) await api.setStudyStatus(id, "removed");
                  else await api.saveStudyBlock({ id, domain_id: from.domain_id, date: from.date, start_min: null, duration_min: from.duration_min });
                }
              }).catch((e) => {
                setError(errorMessage(e));
                setToast(undone);
              }),
          };
          setToast(undone);
        }
      }
    });

  const plan = data?.week_start === monday ? data : undefined;
  const islands = (plan?.islands ?? []).map((i) => ({ ...i, ...local[blockId(i.id)] }));
  const meals = (plan?.meals ?? []).map((m) => ({ ...m, ...local[mealBlock(m.id)] }));
  const allStudy = (plan?.study.blocks ?? []).map((b) => ({ ...b, ...local[studyBlock(b.id)] }));
  const studies = allStudy.filter(hasHour);
  const external = plan?.external ?? [];
  const outside = external.filter((e) => !e.all_day);
  const studyMax = plan?.study.session_max_min ?? MIN_STUDY;
  /** Where the grid draws a block: also while it is dragged or edited in the panel. */
  const drawn = (block: string, saved: Slot): Slot => {
    const { date, start_min, duration_min } = [carrying, preview].find((p) => p?.block === block) ?? saved;
    return { date, start_min, duration_min };
  };
  const slotOf = (i: PlanIsland) => drawn(blockId(i.id), i);
  const themes = plan?.themes ?? [];
  const themeOf = (id: number) => themes.find((t) => t.id === id);
  const active = themes.filter((t) => !t.archived);
  const defaultTheme = active.find((t) => t.id === lastTheme && t.key !== "body") ?? active.find((t) => t.key !== "body") ?? active[0];

  const draft = (slot: Slot, session?: UnplacedSession) => {
    const theme = session ? themes.find((t) => t.key === "body") : defaultTheme;
    if (!theme) return;
    dropProposals();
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
    setSharing(null);
    try {
      const p = await api.proposeWeek(monday, today, nowMin);
      if (shown.current !== monday) return;
      // While preparing, the hour of a match comes from whoever books the court.
      const padel = new Set(prep ? plan?.unplaced.filter(isPadel).map((s) => s.calendar_entry_id) : []);
      const rest = <T extends { calendar_entry_id: number }>(all: T[]) => all.filter((x) => !padel.has(x.calendar_entry_id));
      setProposal({ placed: rest(p.placed), no_room: rest(p.no_room) });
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
  /** For an island: the panel stays open, since the island is saved next. */
  const newTheme = async (name: string): Promise<number | AppError> => {
    try {
      return (await change(() => api.saveTheme({ id: null, name, color: newThemeColor(name, themes), weekly_goal_min: null }))).id;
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
  const from = firstMinute([...islands, ...meals, ...studies, ...outside, ...(sharing?.placed ?? []), ...[carrying, preview].filter((p) => p !== null), ...(panel?.kind === "draft" ? [panel.island] : [])]);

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
  const dragBlock = (e: PointerEvent, b: GridBlock, kind: "move" | "resize") => {
    const i = islands.find((x) => blockId(x.id) === b.id);
    const m = meals.find((x) => mealBlock(x.id) === b.id);
    const s = studies.find((x) => studyBlock(x.id) === b.id);
    const saved = i ?? m ?? s;
    const grab = point(e.clientX, e.clientY);
    if (!saved || !grab) return;
    const slot = drawn(b.id, saved);
    drag(
      e,
      b.id,
      (x, y) => {
        const p = point(x, y);
        if (!p) return null;
        const length = p.min - slot.start_min;
        if (kind === "resize" && s) return { ...slot, duration_min: clamp(Math.round(length / STUDY_STEP) * STUDY_STEP, MIN_STUDY, Math.min(longestFor(s.domain_id, studyMax), DAY_END - slot.start_min)) };
        if (kind === "resize") return { ...slot, duration_min: clamp(snap(length), MIN_DURATION, Math.min(MAX_DURATION, DAY_END - slot.start_min)) };
        return { ...slot, date: addDays(monday, p.day), start_min: clamp(snap(p.min - (grab.min - slot.start_min)), from, DAY_END - slot.duration_min) };
      },
      (to) => {
        if (sameSlot(to, slot)) return;
        if (i) moveTo(i, to);
        else if (m) void moveMeal(m, to).then((err) => err && setError(err.message));
        else if (s) void moveStudy(s, to).then((err) => err && setError(err.message));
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

  /** A study session without an hour, from the side column to the grid. */
  const dragStudy = (e: PointerEvent, b: StudyBlock) => {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    drag(
      e,
      studyBlock(b.id),
      (x, y) => {
        const p = point(x, y);
        return p && { date: addDays(monday, p.day), start_min: clamp(snap(p.min), from, DAY_END - b.duration_min), duration_min: b.duration_min };
      },
      (to) => void moveStudy(b, to).then((err) => err && setError(err.message)),
    );
  };

  const onKey = (e: KeyboardEvent, b: GridBlock) => {
    const i = islands.find((x) => blockId(x.id) === b.id);
    const m = meals.find((x) => mealBlock(x.id) === b.id);
    const s = studies.find((x) => studyBlock(x.id) === b.id);
    const saved = i ?? m ?? s;
    const ext = outside.find((x) => externalBlock(x) === b.id);
    if (ext && (e.key === "Enter" || e.key === " ")) {
      e.preventDefault();
      openExternal(ext.key);
    }
    if (!saved || e.metaKey || e.ctrlKey || e.altKey) return;
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      if (i) openIsland(i.id);
      else if (m) openMeal(m.id);
      else openStudy(saved.id);
      return;
    }
    if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      if (i) void remove(i);
      else if (m) removeMeal(m);
      else if (s?.status === "pending") void removeStudy(s);
      return;
    }
    const [days, minutes] = ({ ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -STEP], ArrowDown: [0, STEP] } as Record<string, [number, number]>)[e.key] ?? [0, 0];
    if (!days && !minutes) return;
    e.preventDefault();
    if (!b.movable) return;
    const was = drawn(b.id, saved);
    const slot = { ...was };
    // A meal always takes the same time.
    if (e.shiftKey && minutes && m) return;
    if (e.shiftKey && minutes && s) slot.duration_min = clamp(was.duration_min + Math.sign(minutes) * STUDY_STEP, MIN_STUDY, Math.min(Math.max(longestFor(s.domain_id, studyMax), was.duration_min), DAY_END - was.start_min));
    else if (e.shiftKey && minutes) slot.duration_min = clamp(was.duration_min + minutes, MIN_DURATION, Math.min(MAX_DURATION, DAY_END - was.start_min));
    else {
      const to = addDays(was.date, days);
      if (to >= monday && to < addDays(monday, 7)) slot.date = to;
      slot.start_min = clamp(was.start_min + minutes, 0, DAY_END - was.duration_min);
    }
    if (sameSlot(slot, was)) return;
    if (i) moveTo(i, slot);
    else if (m) void moveMeal(m, slot).then((err) => err && setError(err.message));
    else if (s) void moveStudy(s, slot).then((err) => err && setError(err.message));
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
  const foodColor = themes.find((t) => t.key === "food")?.color;
  for (const m of meals)
    blocks.push({
      id: mealBlock(m.id),
      ...drawn(mealBlock(m.id), m),
      title: m.name,
      color: foodColor,
      kind: "meal",
      state: m.status === "completed" ? "done" : m.status === "skipped" ? "skipped" : undefined,
      selected: panel?.kind === "meal" && panel.id === m.id,
      movable: m.status === "planned",
    });
  const learnColor = themes.find((t) => t.key === "learn")?.color;
  for (const b of studies)
    blocks.push({
      id: studyBlock(b.id),
      ...drawn(studyBlock(b.id), b),
      title: b.title,
      color: learnColor,
      kind: "study",
      state: b.status === "done" ? "done" : b.status === "skipped" ? "skipped" : undefined,
      selected: panel?.kind === "study" && panel.id === b.id,
      movable: b.status === "pending",
    });
  for (const e of outside)
    blocks.push({
      id: externalBlock(e),
      date: e.date,
      start_min: e.start_min,
      duration_min: e.duration_min,
      title: e.title || UNTITLED,
      kind: "external",
      calendar: e.calendar,
      selected: panel?.kind === "external" && panel.key === e.key,
      movable: false,
    });
  // One that waits for an hour, where it would go.
  const openedStudy = panel?.kind === "study" ? allStudy.find((b) => b.id === panel.id) : undefined;
  const studyInHand = allStudy.find((b) => !hasHour(b) && (carrying?.block === studyBlock(b.id) || b === openedStudy));
  if (studyInHand) {
    const id = studyBlock(studyInHand.id);
    const offered = panel?.kind === "study" ? panel.offered : undefined;
    const { date, start_min, duration_min } = drawn(id, { date: studyInHand.date, start_min: offered ?? FALLBACK_STUDY, duration_min: studyInHand.duration_min });
    blocks.push({ id, date, start_min, duration_min, title: studyInHand.title, color: learnColor, kind: "draft", movable: false });
  }
  for (const [k, p] of (sharing?.placed ?? []).entries())
    blocks.push({ id: `sharing-${k}`, date: p.date, start_min: p.start_min, duration_min: p.duration_min, title: p.title, color: learnColor, kind: "proposal", movable: false });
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
  const openedMeal = panel?.kind === "meal" ? meals.find((m) => m.id === panel.id) : undefined;
  const openedExternal = panel?.kind === "external" ? external.find((e) => e.key === panel.key) : undefined;
  const edited = panel?.kind === "theme" ? themeOf(panel.id ?? -1) : undefined;
  const canFill = addDays(monday, 6) >= today;
  const editTheme = (t: PlanTheme | null) => setPanel({ kind: "theme", id: t?.id ?? null });
  const otherMeals = () =>
    setQuestion({ message: "Cambiaré las comidas pendientes que propuso la app. Las que elegiste tú y las ya comidas se quedan.", confirm: () => void fillMeals(true) });
  const goToStep = (s: Step) => {
    close();
    dropProposals();
    setStep(s);
  };
  const trayActions = { onPlace: (s: UnplacedSession) => void place(s), onDragStart: dragSession, onPlaceStudy: (b: StudyBlock) => void placeStudy(b), onDragStudy: dragStudy };
  const trainable = plan?.unplaced.filter((s) => !isPadel(s)) ?? [];
  const somethingOpen = !!(proposal || sharing || panel?.kind === "draft" || open || openedMeal || openedStudy || openedExternal || panel?.kind === "theme");

  return (
    <main
      className="week"
      onKeyDown={(e) => {
        // During a drag, Escape only drops what is being carried.
        if (e.key === "Escape" && !stopDrag.current && (panel || proposal || sharing)) {
          close();
          dropProposals();
        }
      }}
    >
      {prep ? (
        <header className="wk-head prep-head">
          <h1>Prepara tu semana</h1>
          <div className="row">
            {[weekStart(today), addDays(weekStart(today), 7)].map((m, k) => (
              <button key={m} type="button" className="btn btn-ghost" aria-pressed={m === monday} onClick={() => m !== monday && openWeek(m)}>
                {k === 0 ? "Esta semana" : "La próxima"}
              </button>
            ))}
            <p>{weekTitle(monday)}</p>
            <span className="wk-gap" />
            <button type="button" className="btn btn-ghost" onClick={() => prep.onDone(monday)}>
              Salir
            </button>
          </div>
          <nav aria-label="Pasos">
            <ol>
              {STEPS.map((s, k) => (
                <li key={s.id}>
                  <button type="button" aria-current={s.id === step ? "step" : undefined} onClick={() => goToStep(s.id)}>
                    {k + 1}. {s.label}
                  </button>
                </li>
              ))}
            </ol>
          </nav>
        </header>
      ) : (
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
            {props.onOpenCalendar && calendarSync.data && !calendarSync.data.connected && calendarSync.data.access !== "unsupported" && (
              <button type="button" className="btn btn-ghost" onClick={props.onOpenCalendar}>
                Conectar calendario
              </button>
            )}
            <span className="wk-gap" />
            {props.onPrepare && (
              <button type="button" className="btn btn-ghost" onClick={() => props.onPrepare?.(prepWeek(today, monday))}>
                Preparar la semana
              </button>
            )}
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
      )}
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
      {plan?.external_status === "failed" && (calendarSync.data?.access ?? "granted") === "granted" && (
        <p className="banner banner-warn" role="status">
          No se han podido leer los eventos de tu calendario. El resto de la semana está al día.
        </p>
      )}
      <div className="wk-main">
        <WeekGrid
          weekStart={monday}
          today={today}
          nowMin={nowMin}
          from={from}
          ready={plan !== undefined}
          blocks={blocks}
          allDay={external.filter((e) => e.all_day)}
          onAllDay={(e) => openExternal(e.key)}
          focus={focus}
          reveal={reveal}
          areaRef={area}
          onSelect={(b) => {
            if (dragged.current) return;
            const i = islands.find((x) => blockId(x.id) === b.id);
            if (i) openIsland(i.id);
            const m = meals.find((x) => mealBlock(x.id) === b.id);
            if (m) openMeal(m.id);
            const s = studies.find((x) => studyBlock(x.id) === b.id);
            if (s) openStudy(s.id);
            const ext = outside.find((x) => externalBlock(x) === b.id);
            if (ext) openExternal(ext.key);
          }}
          onEmpty={(day, min) => {
            if (dragged.current || !plan) return;
            draft({ date: addDays(monday, day), start_min: clamp(Math.floor(min / 30) * 30, 0, DAY_END - NEW_DURATION), duration_min: NEW_DURATION });
          }}
          onDragStart={dragBlock}
          onKey={onKey}
        />
        <aside className="wk-side" aria-label="Detalle de la semana">
          {prep && plan && (
            <PrepSteps
              key={monday}
              step={step}
              onStep={goToStep}
              plan={{ ...plan, islands }}
              today={today}
              blocks={blocks}
              allDay={external.filter((e) => e.all_day)}
              defaultTheme={defaultTheme?.id}
              change={change}
              onAdded={(text, at) => {
                setToast({ text });
                if (at) setReveal(at);
              }}
              onOpenIsland={(i) => {
                openIsland(i.id);
                // The button that opened it goes away.
                setFocus({ id: blockId(i.id) });
              }}
              onMatch={setMatch}
              onSetUp={prep.onSetUp}
              hidden={somethingOpen}
              trays={{
                train: (
                  <>
                    {trainable.length === 0 ? (
                      <p className="muted">Todos tus entrenos tienen hora.</p>
                    ) : (
                      <>
                        <button type="button" className="btn btn-primary" onClick={() => void propose()}>
                          Proponer horas
                        </button>
                        {plan.unplaced.some(isPadel) && (
                          <div className="prep-pane">
                            <p className="muted">Hay pádel sin hora. La propuesta le guarda un hueco, pero su hora la pones tú: mejor antes de proponer.</p>
                            <button type="button" className="btn-text" onClick={() => goToStep("padel")}>
                              Ponerle hora
                            </button>
                          </div>
                        )}
                        <Tray plan={plan} sessions={trainable} study={[]} {...trayActions} />
                      </>
                    )}
                  </>
                ),
                study: (
                  <>
                    <Tray plan={plan} sessions={[]} study={waitingStudy(plan)} {...trayActions} />
                    <StudySummary study={plan.study} canShare={canFill} onShare={() => void shareStudy()} />
                  </>
                ),
                meals: <Meals plan={plan} canFill={canFill} onFill={() => void fillMeals(false)} onOther={otherMeals} onTemplates={() => setTemplates(true)} />,
                time: <ThemeTime plan={plan} onEditTheme={editTheme} onRestoreTheme={(t) => void archive(t, false)} />,
              }}
              onDone={() => prep.onDone(monday)}
            />
          )}
          {!plan ? (
            <p className="muted">Cargando…</p>
          ) : proposal ? (
            <ProposalPanel proposal={proposal} onAccept={() => void accept(proposal)} onCancel={() => setProposal(null)} />
          ) : sharing ? (
            <StudyProposalPanel
              proposal={sharing}
              onDrop={(s) => setSharing({ ...sharing, placed: sharing.placed.filter((x) => x !== s) })}
              onAccept={() => void acceptStudy(sharing)}
              onCancel={() => setSharing(null)}
            />
          ) : panel?.kind === "draft" ? (
            <IslandPanel
              key={`draft-${panel.key}`}
              island={panel.island}
              sessionTitle={panel.session && sessionName(panel.session.title)}
              themes={themes}
              onSlot={(s) => setPreview({ block: "draft", ...s })}
              onSave={save}
              onNewTheme={newTheme}
              study={plan.study.status === "ready" ? { max: studyMax, onSave: newStudy } : undefined}
              onMatch={panel.session && isPadel(panel.session) ? () => setMatch(panel.session?.calendar_entry_id) : undefined}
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
              onNewTheme={newTheme}
              onRemove={() => void remove(open)}
              onClose={() => {
                close();
                setFocus({ id: blockId(open.id) });
              }}
              onStart={open.session?.kind === "strength" && open.session.status === "pending" && open.session.movable ? () => void start(open.session?.calendar_entry_id ?? 0) : undefined}
              onMatch={open.session && isPadel({ kind: open.session.kind, title: open.title }) ? () => setMatch(open.session?.calendar_entry_id) : undefined}
              onStatus={open.session ? (to) => void setStatus(open.session?.calendar_entry_id ?? 0, to) : undefined}
            />
          ) : openedMeal ? (
            <MealPanel
              // Another hour, wherever it was changed, starts the form again.
              key={`${openedMeal.id}-${openedMeal.date}-${openedMeal.start_min}`}
              meal={openedMeal}
              busy={mealBusy}
              error={mealError}
              onSlot={(s) => setPreview({ block: mealBlock(openedMeal.id), ...s })}
              onMove={(s) => void moveMeal(openedMeal, s).then((e) => e && setMealError(e.message))}
              onServings={(servings) => void onMeal(() => api.updateMeal(openedMeal.id, { servings }))}
              onCook={() => props.onCook({ kind: "meal", id: openedMeal.id, name: openedMeal.name, eaten: openedMeal.status === "completed" })}
              onChange={() => setChanging(openedMeal)}
              onAdjust={() => setAdjusting(openedMeal)}
              onRepeat={() => setRepeating(openedMeal)}
              onEat={(eaten) => void onMeal(() => (eaten ? api.logMeal(openedMeal.id) : api.undoMealLog(openedMeal.id)))}
              onSkip={(skipped) => void onMeal(() => api.updateMeal(openedMeal.id, { skipped }))}
              onRemove={() => removeMeal(openedMeal)}
              onClose={() => {
                close();
                setFocus({ id: mealBlock(openedMeal.id) });
              }}
            />
          ) : openedStudy ? (
            <StudyPanel
              // Another slot, wherever it was changed, starts the form again.
              key={`${openedStudy.id}-${openedStudy.date}-${openedStudy.start_min}-${openedStudy.duration_min}`}
              block={openedStudy}
              offered={panel?.kind === "study" ? panel.offered : undefined}
              max={longestFor(openedStudy.domain_id, studyMax)}
              busy={studyBusy}
              error={studyError}
              onSlot={(s) => setPreview({ block: studyBlock(openedStudy.id), ...s })}
              onMove={(s) => void moveStudy(openedStudy, s).then((e) => e && setStudyError(e.message))}
              onStudy={
                openedStudy.domain_id === null
                  ? undefined
                  : () =>
                      props.onStudy(
                        isWorkshop(openedStudy.domain_id)
                          ? { kind: "workshop", domainId: openedStudy.domain_id, blockId: openedStudy.id }
                          : { kind: "session", domainId: openedStudy.domain_id!, minutes: openedStudy.duration_min, blockId: openedStudy.id },
                      )
              }
              onStatus={(to) => void onStudyStatus(openedStudy, to)}
              onRemove={() => void removeStudy(openedStudy)}
              onClose={() => {
                close();
                setFocus({ id: studyBlock(openedStudy.id) });
              }}
            />
          ) : openedExternal ? (
            <ExternalPanel
              key={openedExternal.key}
              event={openedExternal}
              onClose={() => {
                close();
                setFocus({ id: externalBlock(openedExternal) });
              }}
            />
          ) : panel?.kind === "theme" ? (
            <ThemeForm
              key={panel.id ?? "new"}
              theme={edited}
              suggested={freeColor(themes)}
              onSave={saveTheme}
              onArchive={edited && !edited.archived ? () => void archive(edited, true) : undefined}
              onClose={close}
            />
          ) : prep ? null : (
            <WeekSummary
              plan={{ ...plan, islands }}
              {...trayActions}
              onShareStudy={() => void shareStudy()}
              onEditTheme={editTheme}
              onRestoreTheme={(t) => void archive(t, false)}
              canFill={canFill}
              onFillMeals={() => void fillMeals(false)}
              onTemplates={() => setTemplates(true)}
              onOtherMeals={otherMeals}
            />
          )}
        </aside>
      </div>
      {changing && (
        <MealOptionsLayer
          meal={changing}
          onClose={() => setChanging(undefined)}
          onChanged={(m) => {
            setChanging(undefined);
            setToast({ text: `Ahora toca ${dishInText(m.name)}` });
            // The meal can come back with another id.
            void load().then(() => setPanel({ kind: "meal", id: m.id }));
          }}
        />
      )}
      {adjusting && (
        <MealLogLayer
          meal={adjusting}
          today={today}
          onClose={() => setAdjusting(undefined)}
          onLogged={(l) => {
            setAdjusting(undefined);
            setToast({ text: loggedText(l) });
            void load();
          }}
        />
      )}
      {repeating && <RepeatLayer meal={repeating} today={today} onClose={() => setRepeating(undefined)} onChanged={() => void load()} />}
      {match !== undefined && (
        <MatchLayer
          today={today}
          entryId={match}
          onClose={() => setMatch(undefined)}
          onDone={() => {
            setMatch(undefined);
            // It can have another day or hour now, or be gone.
            close();
            if (open) setFocus({ id: blockId(open.id) });
            void load();
          }}
        />
      )}
      {templates && <TemplatesLayer monday={monday} today={today} onClose={() => setTemplates(false)} onChanged={() => void load()} />}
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
