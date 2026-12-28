// Home: what comes next, a meal, some study or the session, with one button to start. Below, the day by
// hour, the week, the main goal and at most one piece of advice. Each block loads on its
// own: one failure never hides the session.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { StudyBlock } from "../../ipc/bindings/StudyBlock";
import type { StartWorkout } from "../../ipc/bindings/StartWorkout";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import type { Today } from "../../ipc/bindings/learn/Today";
import { capitalize } from "../../shared/capitalize";
import { addDays, dayLabel, durationText, weekStart } from "../../shared/dates";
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
import { sizeText, topicWord } from "../learn/labels";
import type { StudyTarget } from "../learn/session/SessionLayer";
import { isPadel, matchSummary } from "../padel/labels";
import { MatchLayer } from "../padel/MatchLayer";
import { useMatch } from "../padel/useMatch";
import { AdviceWarning } from "../recommendations/AdviceWarning";
import { detectedText } from "../recommendations/labels";
import { BringData } from "./BringData";
import { dayItems, nextUp } from "./day";
import { DayLine } from "./DayLine";
import { MealHero } from "./MealHero";
import { LogLayer } from "../food/log/LogLayer";
import { loggedText } from "../food/log/MealLogLayer";
import { PrepNotice } from "./PrepNotice";
import { prepDue } from "../week/prep/prep";
import { doseText, itemsZone, sessionItems, todayState, weekSessions, whenText } from "./session";
import { nextTitle, StudyHero, studyDomain } from "./StudyHero";
import { useFoodDay } from "./useFoodDay";
import { useStudyDay } from "./useStudyDay";

const countText = (n: number) => (n > 0 ? `${n} ${n === 1 ? "ejercicio" : "ejercicios"}` : "");
/** Id of the session that Aprender proposes, which is not in the week. */
const PROPOSED = "study";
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
  onStudy: (t: StudyTarget) => void;
  onOpenNutrition: () => void;
  onSetUpFood: () => void;
  onSetUpLearn: () => void;
  onOpenCredits: () => void;
  /** Offer to prepare the week; `dismissed` is the week it was turned down for. */
  prep?: { dismissed?: string; onPrepare: (monday: string) => void; onDismiss: (monday: string) => void };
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
  const learning = useStudyDay(today);
  /** Item of the day brought to the top by hand. */
  const [picked, setPicked] = useState<string>();
  const [logging, setLogging] = useState(false);
  /** What was said about the last thing logged. */
  const [logged, setLogged] = useState<string>();
  /** Apps whose data have just been brought. */
  const [brought, setBrought] = useState<string>();
  const main = useRef<HTMLElement>(null);
  const acted = useRef(false);
  const from = weekStart(today);
  const due = prepDue(today, nowMin);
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
  /** The entry whose match is open. */
  const [openMatch, setOpenMatch] = useState<number>();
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
  const padel = other && isPadel(other) ? other.id : undefined;
  const match = useMatch(padel, today);
  const activity = other && activityLook(other, byId);
  const shown = activity?.art ?? known.find((e) => e.clip) ?? lead ?? (state?.kind === "no-plan" ? library.data?.exercises.find((e) => e.clip) : undefined);
  const meals = food.kind === "ready" ? food.day.meals : [];
  const study = learning.kind === "ready" ? learning.study : undefined;
  const day = food.kind === "ready" || study ? dayItems({ meals, study: study?.blocks ?? [], state, other, hours: calendar.data?.hours ?? [] }) : [];
  // Until the plan answers there is no way to know what comes first.
  const top = !active && (state || plan.error || calendar.error) ? (day.find((i) => i.id === picked) ?? nextUp(day, nowMin)) : undefined;
  const mealOnTop = top?.kind === "meal" ? top.meal : undefined;
  // A day of study with nothing planned: what Aprender proposes, once the rest is done.
  const mustStudy = study?.plan.status === "ready" && study.plan.spentMinutes === 0 && study.blocks.length === 0 && (state?.kind === "done" || state?.kind === "rest");
  const proposed = study && !active && studyDomain(study.plan) && (picked === PROPOSED || (!top && mustStudy));
  const studyOnTop = proposed ? {} : top?.kind === "study" ? { block: top.block } : undefined;
  const elsewhere = mealOnTop ?? studyOnTop;
  // What the user pressed goes away with its block: the focus goes to the new title.
  const bringFood = food.kind === "off" && food.adoptable;
  const bringLearn = learning.kind === "off" && learning.adoptable;
  // What is left to bring counts too: once it lands, the title that may have changed takes the focus.
  const view = `${proposed ? PROPOSED : top?.id}-${mealOnTop?.status ?? studyOnTop?.block?.status}-${bringFood}-${bringLearn}`;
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
        const noteMatch = padel !== undefined && (
          <button type="button" className="btn btn-on btn-xl" onClick={() => setOpenMatch(padel)}>
            {match.data?.result ? "Ver el partido" : "Apuntar resultado"}
          </button>
        );
        return {
          title: other ? `Hoy, ${other.title}` : next ? "Hoy descansas" : "Sin sesiones a la vista",
          lead: [match.data && matchSummary(match.data), next ? `La próxima es ${sessionInText(next.title)}, ${whenText(next.date, today)}.` : "Elige qué días entrenas y aparecerán aquí."].filter(Boolean).join(" "),
          actions: next ? (
            <>
              {noteMatch}
              <button type="button" className="btn btn-outline" disabled={busy} onClick={() => void startNow(next)}>
                {padel === undefined ? "Hacerla hoy" : `Hacer hoy ${sessionInText(next.title)}`}
              </button>
              <button type="button" className="btn-text" onClick={props.onOpenPlan}>
                Ver el plan
              </button>
            </>
          ) : (
            <>
              {noteMatch}
              <button type="button" className={padel === undefined ? "btn btn-primary btn-xl" : "btn btn-outline"} onClick={props.onOpenPlan}>
                Elegir días
              </button>
            </>
          ),
        };
      }
    }
  };
  // Food and study answer a moment later: without this the top of the screen would change under the pointer.
  const h = (food.kind === "loading" || learning.kind === "loading") && !active ? undefined : head();
  const loadError = !active && !state ? (plan.error ?? calendar.error) : undefined;
  const sessions = calendar.data ? weekSessions(calendar.data, today) : [];
  const doneCount = sessions.filter((s) => s.status === "completed").length;
  const zoneOfEntry = (e: CalendarEntry) => itemsZone(sessionItems(e, plan.data?.routines.find((r) => r.routine.id === e.routine_id), calendar.data), byId) ?? "push";
  const goal = goals.data && mainGoal(goals.data);
  // Referral notes of the plan: until the first workout is done (Plan always shows them).
  const healthNotes = trained.data && trained.data.total > 0 ? [] : (plan.data?.notes ?? []);
  const first = advice.data?.items[0];
  // Only until the first workout is done: later, not using them is a choice.
  const isNew = !active && trained.data?.total === 0;
  const offerFood = isNew && food.kind === "off" && !bringFood;
  const offerLearn = isNew && learning.kind === "off" && !bringLearn;

  return (
    <main className="page today" ref={main}>
      {openMatch !== undefined && (
        <MatchLayer
          today={today}
          entryId={openMatch}
          onClose={() => setOpenMatch(undefined)}
          onDone={() => {
            setOpenMatch(undefined);
            calendar.reload();
            match.reload();
          }}
        />
      )}
      {studyOnTop && study ? (
        <StudyHero
          key={view}
          plan={study.plan}
          block={studyOnTop.block}
          day={capitalize(dayLabel(today))}
          onStudy={props.onStudy}
          onChanged={() => {
            acted.current = true;
            setPicked(undefined);
            learning.reload();
          }}
        />
      ) : mealOnTop ? (
        <MealHero
          meal={mealOnTop}
          day={capitalize(dayLabel(today))}
          onCook={props.onCook}
          today={today}
          onChanged={mealChanged}
          onLogged={(l) => {
            acted.current = true;
            setPicked(undefined);
            setLogged(loggedText(l));
            food.reload();
          }}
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

      {props.prep && due && due !== props.prep.dismissed && (
        <PrepNotice
          key={due}
          monday={due}
          today={today}
          onPrepare={() => props.prep?.onPrepare(due)}
          onDismiss={() => {
            // Its button goes away: the focus goes to the title.
            main.current?.querySelector("h1")?.focus();
            props.prep?.onDismiss(due);
          }}
        />
      )}
      {(bringFood || bringLearn) && (
        <BringData
          food={bringFood}
          learn={bringLearn}
          onBrought={(apps) => {
            // Its button goes away: the focus goes to the title, also if another one takes its place.
            main.current?.querySelector("h1")?.focus();
            acted.current = true;
            setBrought(apps);
            food.reload();
            learning.reload();
          }}
        />
      )}
      {brought && (
        <p className="banner banner-ok page-note" role="status">
          Ya tienes aquí tus datos de {brought}.
        </p>
      )}

      {elsewhere && loadError && (
        <p className="banner banner-error page-note" role="alert">
          {loadError}
        </p>
      )}
      {food.kind === "failed" && (
        <p className="banner banner-warn page-note" role="alert">
          Faltan tus comidas: no se han podido leer. El entrenamiento está bien.
        </p>
      )}
      {learning.kind === "failed" && (
        <p className="banner banner-warn page-note" role="alert">
          Falta tu estudio: no se ha podido leer. Lo demás está bien.
        </p>
      )}

      {(day.some((i) => i.kind === "meal" || i.kind === "study") || (studyOnTop && day.length > 0)) && (
        <DayLine
          items={day}
          current={top?.id}
          zone={itemsZone(plannedItems, byId) ?? "push"}
          exercise={plannedItems.map((i) => byId.get(i.exercise_id)).find((e) => !!e)}
          sessionNote={countText(plannedItems.length)}
          activity={activity}
          topicOf={(b: StudyBlock) => topicWord((study && nextTitle(studyDomain(study.plan, b))) || b.title)}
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

      {items.length > 0 && !elsewhere && (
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
        {(offerFood || offerLearn) && (
          <section aria-label="Además de entrenar">
            <h2>Además de entrenar</h2>
            <p>{[offerFood && "Recetas y comidas para tu semana, con su lista de la compra.", offerLearn && "Sesiones cortas para aprender lo que elijas."].filter(Boolean).join(" ")} Empieza cuando quieras.</p>
            <div className="row">
              {offerFood && (
                <button type="button" className="btn" onClick={props.onSetUpFood}>
                  Empezar con Comida
                </button>
              )}
              {offerLearn && (
                <button type="button" className="btn" onClick={props.onSetUpLearn}>
                  Empezar con Aprender
                </button>
              )}
            </div>
          </section>
        )}
        {food.kind === "ready" && (
          <section aria-label="Lo que has comido">
            <h2>Lo que has comido</h2>
            {(meals.length > 0 || (food.day.energy_kcal.eaten ?? 0) > 0) && <DayBars energy={food.day.energy_kcal} protein={food.day.protein_g} />}
            {meals.length === 0 && <NoMeals today={today} onCreated={food.reload} />}
            {logged && (
              <p className="banner banner-ok" role="status">
                {logged}
              </p>
            )}
            <div className="row">
              <button type="button" className="btn" onClick={() => setLogging(true)}>
                Apuntar algo
              </button>
              <button type="button" className="btn-text" onClick={props.onOpenNutrition}>
                Ver nutrición
              </button>
            </div>
          </section>
        )}
        {elsewhere && state?.kind === "no-plan" && (
          <section aria-label="Tu plan">
            <h2>Empieza por tu plan</h2>
            <p>Todavía no tienes entrenamientos. La app puede proponerte un plan.</p>
            <button type="button" className="btn" onClick={props.onOpenPlan}>
              Ver el plan
            </button>
          </section>
        )}
        {study && !proposed && !study.blocks.some((b) => b.status === "pending") && (
          <StudyOffer plan={study.plan} disabled={active !== null} onPick={() => pick(PROPOSED)} />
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
      {logging && (
        <LogLayer
          start={{ kind: "pick" }}
          today={today}
          onClose={() => setLogging(false)}
          onLogged={(l) => {
            setLogging(false);
            setLogged(l.date === today ? loggedText(l) : `${loggedText(l)} Es del ${dayLabel(l.date)}.`);
            food.reload();
          }}
        />
      )}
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

/** Study as one more option: the day has none planned, or it is done. */
function StudyOffer(props: { plan: Today; disabled: boolean; onPick: () => void }) {
  const { plan } = props;
  const d = studyDomain(plan);
  if (!d) return null;
  const brings = sizeText(d.sizes.find((s) => s.minutes === plan.defaultMinutes));
  return (
    <section aria-label="Estudio">
      <h2>Estudio</h2>
      <p>{plan.spentMinutes > 0 ? `Hoy llevas ${durationText(plan.spentMinutes)}. Si quieres más, sigue con ${d.name}.` : [d.name, nextTitle(d), d.workshop ? "1 hora" : brings].filter(Boolean).join(", ")}</p>
      <button type="button" className="btn" disabled={props.disabled} onClick={props.onPick}>
        {plan.spentMinutes > 0 ? "Seguir estudiando" : "Ver la sesión"}
      </button>
    </section>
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
