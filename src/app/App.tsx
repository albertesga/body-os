import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../ipc/api";
import type { PlanIsland } from "../ipc/bindings/PlanIsland";
import type { UserProfile } from "../ipc/bindings/UserProfile";
import type { WorkoutView } from "../ipc/bindings/WorkoutView";
import { noticeText } from "../features/calendar/labels";
import { useCalendarSync } from "../features/calendar/useCalendarSync";
import { CookLayer, type CookTarget } from "../features/food/CookLayer";
import { FoodGate } from "../features/food/FoodGate";
import { NutritionScreen } from "../features/food/NutritionScreen";
import { RecipesScreen } from "../features/food/RecipesScreen";
import { ShoppingScreen } from "../features/food/ShoppingScreen";
import { ExerciseLibraryScreen } from "../features/exercises/ExerciseLibraryScreen";
import { useExerciseLibrary } from "../features/exercises/useExerciseLibrary";
import { GoalsScreen } from "../features/goals/GoalsScreen";
import { ImportsScreen } from "../features/imports/ImportsScreen";
import { LearnGate } from "../features/learn/LearnGate";
import { LearnLayers, type LearnLayer } from "../features/learn/LearnLayers";
import { LibraryScreen } from "../features/learn/LibraryScreen";
import { JotContext } from "../features/learn/notes/JotContext";
import { JotLayer } from "../features/learn/notes/JotLayer";
import { PathScreen } from "../features/learn/PathScreen";
import { PracticeScreen } from "../features/learn/PracticeScreen";
import { LearnProgressScreen } from "../features/learn/ProgressScreen";
import type { StudyTarget } from "../features/learn/session/SessionLayer";
import { OnboardingWizard } from "../features/onboarding/OnboardingWizard";
import { MatchesScreen } from "../features/padel/MatchesScreen";
import { PlanScreen } from "../features/plan/PlanScreen";
import { ProgressScreen } from "../features/progress/ProgressScreen";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { TodayScreen } from "../features/today/TodayScreen";
import { toInput } from "../features/week/input";
import type { SetUp } from "../features/week/prep/PrepSteps";
import { WeekScreen } from "../features/week/WeekScreen";
import { GuidedWorkout } from "../features/workout/GuidedWorkout";
import { Toast } from "../shared/Toast";
import { useToday } from "../shared/useToday";
import { useLoad } from "../shared/useLoad";
import { Crumb } from "./Crumb";
import { ErrorBoundary } from "./ErrorBoundary";
import { Fatal } from "./Fatal";
import { routeForDestination, routeOf, type Route, type Screen } from "./routes";
import { Sidebar } from "./Sidebar";

type State = { kind: "loading" } | { kind: "error"; message: string } | { kind: "onboarding" } | { kind: "ready"; profile: UserProfile };

/** Loads the anatomy catalog (for the muscle map and figures) and the library on mount. */
function LibraryRoute(props: { muscle?: string | null; onShowOnMap: (id: string) => void; onOpenCredits: () => void }) {
  const lib = useExerciseLibrary();
  const catalog = useLoad(api.listMuscleRegions);
  if (catalog.error)
    return (
      <p className="banner banner-error" role="alert">
        {catalog.error}
      </p>
    );
  if (!catalog.data) return <p className="loading">Cargando…</p>;
  return <ExerciseLibraryScreen lib={lib} catalog={catalog.data} initialMuscle={props.muscle} onShowOnMap={props.onShowOnMap} onOpenCredits={props.onOpenCredits} />;
}

/** Going back to a copy changes everything at once: the app starts again with it. */
export function App(props: { today?: string }) {
  const [restored, setRestored] = useState(0);
  const [told, setTold] = useState(true);
  return (
    <>
      <PlanOs
        key={restored}
        today={props.today}
        onRestored={() => {
          setRestored((n) => n + 1);
          setTold(false);
        }}
      />
      {!told && <Toast text="Copia restaurada. Lo que tenías antes está en Ajustes, Copias." onEnd={() => setTold(true)} />}
    </>
  );
}

function PlanOs(props: { today?: string; onRestored: () => void }) {
  const [state, setState] = useState<State>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ screen: "today" });
  const [active, setActive] = useState<WorkoutView | null>(null);
  const [training, setTraining] = useState(false);
  const [cooking, setCooking] = useState<CookTarget>();
  /** What Aprender has open over the screen, the last one on top. */
  const [learning, setLearning] = useState<LearnLayer[]>([]);
  /** Meals recorded from the kitchen and what is done in a layer of Aprender: the screen below
   * reads its data again. */
  const [changes, setChanges] = useState(0);
  /** Week whose preparation was turned down, until the app closes. */
  const [notNow, setNotNow] = useState<string>();
  const [jotting, setJotting] = useState(false);
  const [jotted, setJotted] = useState(false);
  /** Times the inbox was asked for, to show it also when another tab of Tarjetas is open. */
  const [visits, setVisits] = useState(0);
  const today = useToday(props.today);

  useEffect(() => {
    api.getUserProfile().then(
      (profile) => setState(profile ? { kind: "ready", profile } : { kind: "onboarding" }),
      (e) => setState({ kind: "error", message: errorMessage(e) }),
    );
    // A session left open (app closed mid-workout) is offered back.
    api.getActiveWorkout().then(setActive, () => setActive(null));
  }, []);
  const navigate = useCallback((screen: Screen) => setRoute(routeOf(screen)), []);
  const jot = useCallback(() => setJotting(true), []);
  const ready = state.kind === "ready";
  const calendar = useCalendarSync(today, ready, () => setChanges((n) => n + 1));
  const [undoError, setUndoError] = useState<string>();
  /** macOS is asking for the permission of the calendar. */
  const [asking, setAsking] = useState(false);
  useEffect(() => {
    if (!ready) return;
    // Also while something is being written: what comes to mind does not wait.
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey || e.key.toLowerCase() !== "j") return;
      e.preventDefault();
      jot();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [ready, jot]);

  if (state.kind === "loading") return <p className="loading">Cargando…</p>;
  if (state.kind === "error") return <Fatal message={state.message} onRestored={props.onRestored} />;
  if (state.kind === "onboarding") return <OnboardingWizard today={today} onComplete={(profile) => setState({ kind: "ready", profile })} onRestored={props.onRestored} />;

  const train = (w: WorkoutView) => {
    setActive(w);
    setTraining(true);
  };
  /** The guided workout keeps its own copy while open: read it again when it is needed. */
  const resume = async () => {
    try {
      const w = await api.getActiveWorkout();
      setActive(w);
      if (w) setTraining(true);
    } catch {
      setActive(null);
    }
  };
  const leave = () => {
    setTraining(false);
    setRoute({ screen: "today" });
    api.getActiveWorkout().then(setActive, () => setActive(null));
  };
  const jotLayer = jotting && (
    <ErrorBoundary layer exit={{ label: "Cerrar", onClick: () => setJotting(false) }}>
      <JotLayer
        onClose={() => setJotting(false)}
        onSaved={() => {
          setJotting(false);
          setJotted(true);
          setChanges((n) => n + 1);
        }}
      />
    </ErrorBoundary>
  );
  if (training && active)
    return (
      <>
        <ErrorBoundary exit={{ label: "Salir del entrenamiento", onClick: leave }}>
          <GuidedWorkout
            initial={active}
            onExit={leave}
            onOpenCredits={() => {
              setTraining(false);
              setRoute({ screen: "settings", section: "credits" });
            }}
          />
        </ErrorBoundary>
        {jotLayer}
        {jotted && <Toast text="Guardado en Por ordenar" onEnd={() => setJotted(false)} />}
      </>
    );

  const openCredits = () => {
    setCooking(undefined);
    setRoute({ screen: "settings", section: "credits" });
  };
  const openWeek = () => setRoute({ screen: "week" });
  const prepareWeek = (monday: string) => setRoute({ screen: "week", monday, prepare: true });
  const setUp = (what: SetUp) => setRoute({ screen: what === "food" ? "recipes" : what === "learn" ? "path" : "plan" });
  const openLearn = (l: LearnLayer) => setLearning((all) => [...all, l]);
  const study = (target: StudyTarget) => openLearn({ kind: "study", target });
  const openTopic = (domainId: string, moduleKey: string) => openLearn({ kind: "topic", domainId, moduleKey });
  const closeLearn = (all: boolean) => {
    setLearning((l) => (all ? [] : l.slice(0, -1)));
    setChanges((n) => n + 1);
  };
  const shown = learning.at(-1);
  const { notice } = calendar;
  const openCalendar = () => setRoute({ screen: "settings", section: "calendar" });
  const giveAccess = async () => {
    setAsking(true);
    if (!(await calendar.giveAccess())) openCalendar();
    setAsking(false);
  };
  /** An island deleted in the calendar, back in the week; the next sync publishes it again. */
  const putBack = async (island: PlanIsland) => {
    calendar.dismiss();
    try {
      const r = await api.saveIsland({ ...toInput(island), id: null }, false);
      if (r.needs_confirmation) setUndoError(r.message ?? "No se ha podido deshacer.");
      setChanges((n) => n + 1);
    } catch (e) {
      setUndoError(errorMessage(e));
    }
  };
  return (
    <JotContext value={jot}>
      <div className="shell">
        <Sidebar current={route.screen} onNavigate={navigate} />
        <div className="shell-main">
          {active && route.screen !== "today" && (
            <div className="banner banner-warn resume" role="status">
              Tienes un entrenamiento a medias.
              <button type="button" className="btn btn-primary" onClick={() => void resume()}>
                Continuar
              </button>
            </div>
          )}
          {calendar.accessLost && !(route.screen === "settings" && route.section === "calendar") && (
            <div className="banner banner-warn resume" role="status">
              No ves los eventos de tu calendario porque a Plan OS le falta el permiso de macOS. No se ha perdido nada.
              <button type="button" className="btn" disabled={asking} onClick={() => void giveAccess()}>
                Dar permiso
              </button>
            </div>
          )}
          {calendar.paused && !calendar.accessLost && !(route.screen === "settings" && route.section === "calendar") && (
            <div className="banner banner-warn resume" role="status">
              La sincronización con tu calendario está en pausa.
              <button type="button" className="btn" onClick={openCalendar}>
                Ver
              </button>
            </div>
          )}
          <ErrorBoundary resetKey={route} exit={{ label: "Ir a Hoy", onClick: () => setRoute({ screen: "today" }) }}>
            {route.screen === "week" ? (
              <WeekScreen
                key={`${route.prepare ? "prepare" : "week"}-${route.monday}`}
                today={today}
                monday={route.monday}
                prep={route.prepare ? { onDone: (monday) => setRoute({ screen: "week", monday }), onSetUp: setUp } : undefined}
                onPrepare={prepareWeek}
                refresh={changes}
                onStarted={train}
                onCook={setCooking}
                onStudy={study}
                onOpenCalendar={openCalendar}
              />
            ) : route.screen === "today" ? (
              <TodayScreen
                key={`${active ? `active-${active.session.id}` : "idle"}-${changes}`}
                today={today}
                active={active}
                onStarted={train}
                onContinue={() => void resume()}
                onOpenPlan={() => setRoute({ screen: "plan" })}
                onOpenGoals={(goalId) => setRoute({ screen: "goals", goalId })}
                onOpenProgress={() => setRoute({ screen: "progress", view: "summary" })}
                onOpenAdvice={() => setRoute({ screen: "progress", view: "recommendations" })}
                onCook={setCooking}
                onStudy={study}
                onOpenNutrition={() => setRoute({ screen: "nutrition" })}
                onSetUpFood={() => setRoute({ screen: "recipes" })}
                onSetUpLearn={() => setRoute({ screen: "path" })}
                onOpenCredits={openCredits}
                prep={{ dismissed: notNow, onPrepare: prepareWeek, onDismiss: setNotNow }}
              />
            ) : route.screen === "plan" ? (
              <PlanScreen
                today={today}
                onStarted={train}
                onOpenWorkout={(workoutId) => setRoute({ screen: "progress", view: "history", workoutId })}
                onOpenCredits={openCredits}
              />
            ) : route.screen === "exercises" ? (
              <LibraryRoute
                key={route.muscle ?? "all"}
                muscle={route.muscle}
                onShowOnMap={(highlightId) => setRoute({ screen: "progress", view: "body", highlightId })}
                onOpenCredits={openCredits}
              />
            ) : route.screen === "goals" ? (
              <GoalsScreen
                key={route.goalId ?? "goals"}
                today={today}
                initialGoalId={route.goalId}
                onWorkoutStarted={train}
                onRecordResult={(t) => setRoute(t.kind === "assessment" ? { screen: "progress", view: "assessment", metricId: t.ref_id } : { screen: "today" })}
              />
            ) : route.screen === "progress" ? (
              <ProgressScreen
                today={today}
                route={route}
                onOpen={(view, workoutId) => setRoute({ screen: "progress", view, workoutId })}
                onOpenLibrary={(muscle) => setRoute({ screen: "exercises", muscle })}
                onNavigate={(to, id) => setRoute(routeForDestination(to, id))}
                onStartTraining={() => setRoute({ screen: "today" })}
              />
            ) : route.screen === "matches" ? (
              <MatchesScreen today={today} />
            ) : route.screen === "recipes" ? (
              <FoodGate key="recipes" title="Recetas" today={today} onOpenWeek={openWeek}>
                {(food) => <RecipesScreen state={food} today={today} onCook={setCooking} onOpenWeek={openWeek} onOpenCredits={openCredits} />}
              </FoodGate>
            ) : route.screen === "shopping" ? (
              <FoodGate key="shopping" title="Compra" today={today} onOpenWeek={openWeek}>
                {() => <ShoppingScreen today={today} />}
              </FoodGate>
            ) : route.screen === "nutrition" ? (
              <FoodGate key="nutrition" title="Nutrición" today={today} onOpenWeek={openWeek}>
                {(food) => <NutritionScreen state={food} today={today} />}
              </FoodGate>
            ) : route.screen === "path" ? (
              <LearnGate key="path" title="Camino" onStudy={study}>
                {(learn) => <PathScreen state={learn} refresh={changes} onStudy={study} onOpenTopic={openTopic} onOpenLibrary={() => setRoute({ screen: "cards" })} />}
              </LearnGate>
            ) : route.screen === "practice" ? (
              <LearnGate key="practice" title="Practicar" onStudy={study}>
                {(learn) => <PracticeScreen state={learn} refresh={changes} onStudy={study} onOpenTopic={openTopic} onOpen={openLearn} />}
              </LearnGate>
            ) : route.screen === "cards" ? (
              <LearnGate key="cards" title="Biblioteca" onStudy={study}>
                {(learn) => <LibraryScreen key={`${route.tab ?? "cards"}-${visits}`} state={learn} refresh={changes} tab={route.tab} onOpen={openLearn} />}
              </LearnGate>
            ) : route.screen === "learning" ? (
              <LearnGate key="learning" title="Avance" onStudy={study}>
                {() => <LearnProgressScreen refresh={changes} onOpen={openLearn} />}
              </LearnGate>
            ) : route.section === "imports" ? (
              <>
                <Crumb to="Ajustes" onBack={() => setRoute({ screen: "settings" })} />
                <ImportsScreen onOpenCalendar={openCalendar} />
              </>
            ) : (
              <SettingsScreen
                key={route.section ?? "profile"}
                initialSection={route.section}
                today={today}
                onSync={calendar.take}
                profile={state.profile}
                onSaved={(profile) => setState({ ...state, profile })}
                onRestored={props.onRestored}
                onOpenImports={() => setRoute({ screen: "settings", section: "imports" })}
                onClose={() => setRoute({ screen: "today" })}
              />
            )}
          </ErrorBoundary>
        </div>
        {cooking && (
          <ErrorBoundary layer exit={{ label: "Cerrar", onClick: () => setCooking(undefined) }}>
            <CookLayer
              target={cooking}
              today={today}
              onExit={() => setCooking(undefined)}
              onEaten={() => {
                setCooking(undefined);
                setChanges((n) => n + 1);
                setRoute({ screen: "today" });
              }}
              onOpenCredits={openCredits}
            />
          </ErrorBoundary>
        )}
        {shown && (
          <ErrorBoundary key={learning.length} layer exit={{ label: "Cerrar", onClick: () => closeLearn(false) }}>
            <LearnLayers layer={shown} onOpen={openLearn} onClose={() => closeLearn(false)} onStudied={() => closeLearn(true)} />
          </ErrorBoundary>
        )}
        {jotLayer}
        {jotted && (
          <Toast
            text="Guardado en Por ordenar"
            action={
              learning.length > 0
                ? undefined
                : {
                    label: "Ver",
                    onClick: () => {
                      setJotted(false);
                      setVisits((n) => n + 1);
                      setRoute({ screen: "cards", tab: "inbox" });
                    },
                  }
            }
            onEnd={() => setJotted(false)}
          />
        )}
        {!jotted && undoError && <Toast text={undoError} onEnd={() => setUndoError(undefined)} />}
        {!jotted && !undoError && notice && (
          <Toast key={calendar.shown} text={noticeText(notice)} stay={notice.island !== null} action={notice.island ? { label: "Deshacer", onClick: () => void putBack(notice.island!) } : undefined} onEnd={calendar.dismiss} />
        )}
      </div>
    </JotContext>
  );
}
