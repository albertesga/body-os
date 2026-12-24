// Home: what comes next, a meal or the session, with one button to start. Below, the day by
// hour, the week, the main goal and at most one piece of advice. Each block loads on its
// own: one failure never hides the session.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { StartWorkout } from "../../ipc/bindings/StartWorkout";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { capitalize } from "../../shared/capitalize";
import { addDays, dayLabel, weekStart } from "../../shared/dates";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { ExerciseMotion } from "../../shared/ExerciseMotion";
import { sessionInText, sessionName } from "../../shared/labels";
import { LoadedBar } from "../../shared/LoadedBar";
import { useLoad } from "../../shared/useLoad";
import { zoneOf } from "../../shared/zones";
import { activityLook } from "../calendar/activities";
import { ExerciseLayer } from "../exercises/ExerciseLayer";
import type { CookTarget } from "../food/CookLayer";
import { createMeals } from "../food/createMeals";
import { DayBars } from "../food/DayBars";
import { filledText } from "../food/labels";
import { remainingText } from "../goals/labels";
import { goalVisual, mainGoal } from "../goals/visual";
import { AdviceWarning } from "../recommendations/AdviceWarning";
import { detectedText } from "../recommendations/labels";
import { dayItems, nextUp } from "./day";
import { DayLine } from "./DayLine";
import { MealHero } from "./MealHero";
import { doseText, itemsZone, sessionItems, todayState, weekSessions, whenText } from "./session";
import { useFoodDay } from "./useFoodDay";

const countText = (n: number) => (n > 0 ? `${n} ${n === 1 ? "ejercicio" : "ejercicios"}` : "");
const minuteOf = (d: Date) => d.getHours() * 60 + d.getMinutes();

export function TodayScreen(props: {
  today: string;
  active: WorkoutView | null;
  onStarted: (w: WorkoutView) => void;
  onContinue: () => void;
  onOpenPlan: () => void;
  onOpenGoals: (goalId: number | null) => void;
  onOpenProgress: () => void;
  onOpenAdvice: () => void;
  onCook: (t: CookTarget) => void;
  onOpenNutrition: () => void;
  onOpenCredits: () => void;
  now?: () => Date;
}) {
  const { today, active } = props;
  const [clock] = useState(() => props.now ?? (() => new Date()));
  const [nowMin, setNowMin] = useState(() => minuteOf(clock()));
  useEffect(() => {
    const t = setInterval(() => setNowMin(minuteOf(clock())), 60_000);
    return () => clearInterval(t);
  }, [clock]);
  const food = useFoodDay(today);
  /** Item of the day brought to the top by hand. */
  const [picked, setPicked] = useState<string>();
  const main = useRef<HTMLElement>(null);
  const acted = useRef(false);
  const from = weekStart(today);
  const calendar = useLoad(useCallback(() => api.getCalendar(from, addDays(from, 14), today), [from, today]));
  const plan = useLoad(api.getPlan);
  const library = useLoad(api.getExerciseLibrary);
  const goals = useLoad(useCallback(() => api.listGoals(today), [today]));
  const goalCatalog = useLoad(api.getGoalCatalog);
  const trained = useLoad(useCallback(() => api.listWorkoutHistory({ from: null, to: null, exercise_id: null, limit: 1, offset: 0 }), []));
  const advice = useLoad(useCallback(() => api.getRecommendations(today), [today]));
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const [sheet, setSheet] = useState<string>();
  const [postponing, setPostponing] = useState(false);
  const [confirm, setConfirm] = useState<{ message: string; run: () => Promise<void> }>();
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);

  const pick = (id: string) => {
    acted.current = true;
    setPicked(id);
  };
  const mealChanged = (m: PlannedMeal) => {
    acted.current = true;
    // A meal picked to change it stays on top; once eaten, what comes next takes its place.
    setPicked(picked && m.status !== "completed" ? `meal-${m.id}` : undefined);
    food.reload();
  };

  const run = async (op: () => Promise<void>): Promise<void> => {
    setBusy(true);
    setError(undefined);
    try {
      await op();
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  };
  const start = (input: StartWorkout) => run(async () => props.onStarted(await api.startWorkout(input, today)));
  /** Moves a session; the weekly minimum of the calendar may ask first. */
  const move = (entry: CalendarEntry, date: string, then: () => Promise<void>) => {
    const apply = async (confirmed: boolean): Promise<void> => {
      const r = await api.updateCalendarEntry(entry.id, { type: "move", date }, confirmed);
      if (r.needs_confirmation) return setConfirm({ message: r.message ?? "", run: () => run(() => apply(true)) });
      setConfirm(undefined);
      await then();
    };
    return run(() => apply(false));
  };
  const startNow = (entry: CalendarEntry) => move(entry, today, async () => props.onStarted(await api.startWorkout({ type: "calendar_entry", entry_id: entry.id }, today)));
  const toTomorrow = (entry: CalendarEntry) =>
    move(entry, addDays(today, 1), async () => {
      setPostponing(false);
      calendar.reload();
    });

  const state = plan.data && calendar.data ? todayState(plan.data, calendar.data, today) : undefined;
  const routine = state && state.kind !== "no-plan" ? state.routine : undefined;
  const planned = state?.kind === "session" || state?.kind === "done" ? state.entry : state?.kind === "rest" ? state.next : undefined;
  const plannedItems = sessionItems(planned, routine, calendar.data);
  const items = active ? active.session.exercises.map((e) => ({ exercise_id: e.exercise_id, name: e.exercise_name, dose: doseText(e.planned) })) : plannedItems.map((i) => ({ exercise_id: i.exercise_id, name: byId.get(i.exercise_id)?.name.es ?? (library.data || library.error ? "Ejercicio no disponible" : "Cargando…"), dose: doseText(i) }));
  const known = items.map((i) => byId.get(i.exercise_id)).filter((e): e is Exercise => !!e);
  const lead = known[0];
  // The big picture moves for real when some exercise of the session has a clip. Before
  // the first plan it shows any clip of the library. Another activity keeps the drawing,
  // which takes its colours; the clip brings those of its zone.
  const other = !active && state?.kind === "rest" ? state.others.find((o) => o.status !== "skipped") : undefined;
  const activity = other && activityLook(other, byId);
  const shown = activity?.art ?? known.find((e) => e.clip) ?? lead ?? (state?.kind === "no-plan" ? library.data?.exercises.find((e) => e.clip) : undefined);
  const day = food.kind === "ready" ? dayItems(food.day.meals, state, other, calendar.data?.hours ?? []) : [];
  const meals = food.kind === "ready" ? food.day.meals : [];
  // Until the plan answers there is no way to know what comes first.
  const top = !active && (state || plan.error || calendar.error) ? (day.find((i) => i.id === picked) ?? nextUp(day, nowMin)) : undefined;
  const mealOnTop = top?.kind === "meal" ? top.meal : undefined;
  // What the user pressed goes away with its block: the focus goes to the new title.
  const view = `${top?.id}-${mealOnTop?.status}`;
  useEffect(() => {
    if (acted.current) main.current?.querySelector("h1")?.focus();
    acted.current = false;
  }, [view]);
  const zone = active ? lead && zoneOf(lead) : itemsZone(plannedItems, byId);
  const quiet = !active && !activity?.zone && state && (state.kind === "rest" || state.kind === "no-plan");

  const head = () => {
    if (active)
      return {
        title: `Sigue con ${sessionInText(active.session.title)}`,
        lead: `Llevas ${active.completed_sets} de ${active.planned_sets} series.`,
        actions: (
          <button type="button" className="btn btn-on btn-xl" onClick={props.onContinue}>
            Continuar
          </button>
        ),
      };
    if (!state) return undefined;
    switch (state.kind) {
      case "no-plan":
        return {
          title: "Empieza por tu plan",
          lead: "Dos o tres sesiones de fuerza a la semana, según tus días, con ejercicios que encajan con tu material y tus objetivos. Podrás cambiarlo todo.",
          actions: (
            <button
              type="button"
              className="btn btn-primary btn-xl"
              disabled={busy}
              onClick={() =>
                void run(async () => {
                  await api.applyTrainingPlan(today);
                  plan.reload();
                  calendar.reload();
                })
              }
            >
              Crear mi plan
            </button>
          ),
        };
      case "session": {
        const changed = calendar.data?.changed.find((c) => c.entry_id === state.entry.id);
        const minutes = Math.round((changed?.estimated_duration_s ?? state.routine?.estimated_duration_s ?? state.entry.planned_duration_s ?? 0) / 60);
        const n = items.length;
        return {
          title: `Hoy toca ${sessionInText(state.entry.title)}`,
          lead: [countText(n), minutes > 0 && `unos ${minutes} minutos`].filter(Boolean).join(", "),
          actions: (
            <>
              <button type="button" className="btn btn-on btn-xl" disabled={busy} onClick={() => void start({ type: "calendar_entry", entry_id: state.entry.id })}>
                Empezar
              </button>
              {postponing ? (
                <button type="button" className="btn btn-outline" disabled={busy} onClick={() => void toTomorrow(state.entry)}>
                  Pasarla a mañana
                </button>
              ) : (
                <button type="button" className="btn btn-outline" onClick={() => setPostponing(true)}>
                  Hoy no puedo
                </button>
              )}
              {postponing && (
                <button type="button" className="btn-text" onClick={props.onOpenPlan}>
                  Elegir otro día
                </button>
              )}
            </>
          ),
        };
      }
      case "done":
        return {
          title: `${sessionName(state.entry.title)}, hecha`,
          lead: state.next ? `La próxima es ${sessionInText(state.next.title)}, ${whenText(state.next.date, today)}.` : "No hay más sesiones en el calendario.",
          actions: (
            <button type="button" className="btn btn-on btn-xl" onClick={props.onOpenProgress}>
              Ver progreso
            </button>
          ),
        };
      case "rest": {
        const next = state.next;
        return {
          title: other ? `Hoy, ${other.title}` : next ? "Hoy descansas" : "Sin sesiones a la vista",
          lead: next ? `La próxima es ${sessionInText(next.title)}, ${whenText(next.date, today)}.` : "Elige qué días entrenas y aparecerán aquí.",
          actions: next ? (
            <>
              <button type="button" className="btn btn-outline" disabled={busy} onClick={() => void startNow(next)}>
                Hacerla hoy
              </button>
              <button type="button" className="btn-text" onClick={props.onOpenPlan}>
                Ver el plan
              </button>
            </>
          ) : (
            <button type="button" className="btn btn-primary btn-xl" onClick={props.onOpenPlan}>
              Elegir días
            </button>
          ),
        };
      }
    }
  };
  // The food answers a moment later: without this the top of the screen would change under the pointer.
  const h = food.kind === "loading" && !active ? undefined : head();
  const loadError = !active && !state ? (plan.error ?? calendar.error) : undefined;
  const sessions = calendar.data ? weekSessions(calendar.data, today) : [];
  const doneCount = sessions.filter((s) => s.status === "completed").length;
  const zoneOfEntry = (e: CalendarEntry) => itemsZone(sessionItems(e, plan.data?.routines.find((r) => r.routine.id === e.routine_id), calendar.data), byId) ?? "push";
  const goal = goals.data && mainGoal(goals.data);
  // Referral notes of the plan: until the first workout is done (Plan always shows them).
  const healthNotes = trained.data && trained.data.total > 0 ? [] : (plan.data?.notes ?? []);
  const first = advice.data?.items[0];

  return (
    <main className="page today" ref={main}>
      {mealOnTop ? (
        <MealHero
          meal={mealOnTop}
          day={capitalize(dayLabel(today))}
          onCook={props.onCook}
          onChanged={mealChanged}
        />
      ) : h ? (
        <section className={`hero${quiet ? " hero-idle" : ""}`} data-zone={quiet ? undefined : (activity?.zone ?? zone ?? "push")} aria-label="Sesión de hoy">
          <div className="hero-text">
            <p>{capitalize(dayLabel(today))}</p>
            <div>
              <h1 tabIndex={-1}>{h.title}</h1>
              <p className="lead">{h.lead}</p>
            </div>
            <div>
              <div className="row">{h.actions}</div>
              {confirm && (
                <div className="hero-confirm" role="alertdialog" aria-label="Confirmar cambio">
                  <p>{confirm.message}</p>
                  <div className="row">
                    <button type="button" className="btn btn-on" disabled={busy} onClick={() => void confirm.run()}>
                      Cambiarla igualmente
                    </button>
                    <button type="button" className="btn-text" onClick={() => setConfirm(undefined)}>
                      Dejarla como está
                    </button>
                  </div>
                </div>
              )}
              {error && (
                <p className="banner banner-error" role="alert">
                  {error}
                </p>
              )}
            </div>
          </div>
          <div className="hero-art">{shown && <ExerciseMotion key={shown.id} exercise={activity ? { ...shown, clip: undefined } : shown} />}</div>
        </section>
      ) : loadError ? (
        <div className="page-pad">
          <h1>Hoy</h1>
          <p className="banner banner-error" role="alert">
            {loadError}
          </p>
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}

      {mealOnTop && loadError && (
        <p className="banner banner-error page-note" role="alert">
          {loadError}
        </p>
      )}
      {food.kind === "failed" && (
        <p className="banner banner-warn page-note" role="alert">
          Faltan tus comidas: no se han podido leer. El entrenamiento está bien.
        </p>
      )}

      {day.some((i) => i.kind === "meal") && (
        <DayLine
          items={day}
          current={top?.id}
          zone={itemsZone(plannedItems, byId) ?? "push"}
          exercise={plannedItems.map((i) => byId.get(i.exercise_id)).find((e) => !!e)}
          sessionNote={countText(plannedItems.length)}
          activity={activity}
          onPick={active ? undefined : pick}
        />
      )}

      {healthNotes.length > 0 && (
        <aside className="health-note" aria-label="Antes de empezar">
          {healthNotes.map((n) => (
            <p key={n}>{n}</p>
          ))}
        </aside>
      )}

      {items.length > 0 && !mealOnTop && (
        <ol className="strip" aria-label={!active && state?.kind === "rest" ? "Ejercicios de la próxima sesión" : "Ejercicios de la sesión"}>
          {items.map((i, k) => {
            const e = byId.get(i.exercise_id);
            return (
              <li key={`${i.exercise_id}-${k}`}>
                <button type="button" className="tile" data-zone={e ? zoneOf(e) : zone} disabled={!e} onClick={() => setSheet(i.exercise_id)}>
                  <ExerciseArt exercise={e ?? { name: { es: i.name, en: i.name } }} moving decorative />
                  <span className="tile-name">{i.name}</span>
                  <span className="tile-note">{i.dose}</span>
                </button>
              </li>
            );
          })}
        </ol>
      )}

      <div className="today-cols">
        {food.kind === "ready" && (
          <section aria-label="Lo que has comido">
            <h2>Lo que has comido</h2>
            {meals.length > 0 ? (
              <>
                <DayBars energy={food.day.energy_kcal} protein={food.day.protein_g} />
                <button type="button" className="btn" onClick={props.onOpenNutrition}>
                  Ver nutrición
                </button>
              </>
            ) : (
              <NoMeals today={today} onCreated={food.reload} />
            )}
          </section>
        )}
        {mealOnTop && state?.kind === "no-plan" && (
          <section aria-label="Tu plan">
            <h2>Empieza por tu plan</h2>
            <p>Todavía no tienes entrenamientos. La app puede proponerte un plan.</p>
            <button type="button" className="btn" onClick={props.onOpenPlan}>
              Ver el plan
            </button>
          </section>
        )}
        {sessions.length > 0 && (
          <section aria-label="Tu semana">
            <h2>Tu semana</h2>
            <LoadedBar label={`${doneCount} de ${sessions.length} sesiones hechas esta semana`} plates={sessions.map((s) => ({ zone: zoneOfEntry(s), done: s.status === "completed" }))} />
            <p>
              {doneCount} de {sessions.length} {sessions.length === 1 ? "sesión" : "sesiones"}. Cada disco es una.
            </p>
          </section>
        )}
        {goals.data && (
          <section aria-label="Tu objetivo">
            {goal ? (
              <GoalBlock goal={goal} zone={goalVisual(goal.goal, goalCatalog.data, byId).zone} onOpen={() => props.onOpenGoals(goal.goal.id)} />
            ) : (
              <>
                <h2>Elige un reto</h2>
                <p>Tu primera dominada, un L-sit, el pino… Con fases y ejercicios para cada una.</p>
                <button type="button" className="btn" onClick={() => props.onOpenGoals(null)}>
                  Ver retos
                </button>
              </>
            )}
          </section>
        )}
        {first && (
          <section aria-label="Consejo">
            <h2>Un consejo</h2>
            <p>{detectedText(first, active?.unit ?? "kg")}</p>
            <AdviceWarning rule={first.rule.id} />
            <button type="button" className="btn" onClick={props.onOpenAdvice}>
              {advice.data!.items.length > 1 ? `Ver los ${advice.data!.items.length} consejos` : "Ver qué puedes hacer"}
            </button>
          </section>
        )}
      </div>
      {sheet && <ExerciseLayer exerciseId={sheet} onClose={() => setSheet(undefined)} onOpenCredits={props.onOpenCredits} />}
    </main>
  );
}

function GoalBlock(props: { goal: GoalSummary; zone: ReturnType<typeof goalVisual>["zone"]; onOpen: () => void }) {
  const { goal } = props;
  const r = goal.remaining;
  const reached = r.total_phases - r.phases_left;
  return (
    <>
      <h2>{goal.goal.title}</h2>
      {r.total_phases > 0 && (
        <LoadedBar sized label={`${reached} de ${r.total_phases} fases logradas`} plates={Array.from({ length: r.total_phases }, (_, i) => ({ zone: props.zone, done: i < reached }))} />
      )}
      <p>{remainingText(r)}</p>
      <button type="button" className="btn" onClick={props.onOpen}>
        Ver el camino
      </button>
    </>
  );
}

/** Food is set up and today is empty. */
function NoMeals(props: { today: string; onCreated: () => void }) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState<string>();
  const create = async () => {
    setBusy(true);
    try {
      const r = await createMeals(props.today);
      setNote(filledText(r));
      if (r.created > 0) props.onCreated();
    } catch (e) {
      setNote(errorMessage(e));
    }
    setBusy(false);
  };
  return (
    <>
      <p>Hoy no hay comidas en tu semana.</p>
      <button type="button" className="btn" disabled={busy} onClick={() => void create()}>
        {busy ? "Creando…" : "Crear mis comidas"}
      </button>
      {note && <p role="status">{note}</p>}
    </>
  );
}
