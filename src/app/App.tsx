import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../ipc/api";
import type { UserProfile } from "../ipc/bindings/UserProfile";
import type { WorkoutView } from "../ipc/bindings/WorkoutView";
import { CookLayer, type CookTarget } from "../features/food/CookLayer";
import { FoodGate } from "../features/food/FoodGate";
import { NutritionScreen } from "../features/food/NutritionScreen";
import { RecipesScreen } from "../features/food/RecipesScreen";
import { ShoppingScreen } from "../features/food/ShoppingScreen";
import { ExerciseLibraryScreen } from "../features/exercises/ExerciseLibraryScreen";
import { useExerciseLibrary } from "../features/exercises/useExerciseLibrary";
import { GoalsScreen } from "../features/goals/GoalsScreen";
import { ImportsScreen } from "../features/imports/ImportsScreen";
import { OnboardingWizard } from "../features/onboarding/OnboardingWizard";
import { PlanScreen } from "../features/plan/PlanScreen";
import { ProgressScreen } from "../features/progress/ProgressScreen";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { TodayScreen } from "../features/today/TodayScreen";
import { WeekScreen } from "../features/week/WeekScreen";
import { GuidedWorkout } from "../features/workout/GuidedWorkout";
import { useToday } from "../shared/useToday";
import { useLoad } from "../shared/useLoad";
import { Crumb } from "./Crumb";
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

export function App(props: { today?: string }) {
  const [state, setState] = useState<State>({ kind: "loading" });
  const [route, setRoute] = useState<Route>({ screen: "today" });
  const [active, setActive] = useState<WorkoutView | null>(null);
  const [training, setTraining] = useState(false);
  const [cooking, setCooking] = useState<CookTarget>();
  /** Meals recorded from the kitchen: today reads its day again. */
  const [eaten, setEaten] = useState(0);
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

  if (state.kind === "loading") return <p className="loading">Cargando…</p>;
  if (state.kind === "error")
    return (
      <main className="fatal" role="alert">
        <h1>No se puede abrir Plan OS</h1>
        <p>{state.message}</p>
      </main>
    );
  if (state.kind === "onboarding") return <OnboardingWizard today={today} onComplete={(profile) => setState({ kind: "ready", profile })} />;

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
  if (training && active)
    return (
      <GuidedWorkout
        initial={active}
        onExit={() => {
          setTraining(false);
          setRoute({ screen: "today" });
          api.getActiveWorkout().then(setActive, () => setActive(null));
        }}
        onOpenCredits={() => {
          setTraining(false);
          setRoute({ screen: "settings", section: "credits" });
        }}
      />
    );

  const openCredits = () => {
    setCooking(undefined);
    setRoute({ screen: "settings", section: "credits" });
  };
  const openWeek = () => setRoute({ screen: "week" });
  return (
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
        {route.screen === "week" ? (
          <WeekScreen today={today} onStarted={train} onCook={setCooking} />
        ) : route.screen === "today" ? (
          <TodayScreen
            key={`${active ? `active-${active.session.id}` : "idle"}-${eaten}`}
            today={today}
            active={active}
            onStarted={train}
            onContinue={() => void resume()}
            onOpenPlan={() => setRoute({ screen: "plan" })}
            onOpenGoals={(goalId) => setRoute({ screen: "goals", goalId })}
            onOpenProgress={() => setRoute({ screen: "progress", view: "summary" })}
            onOpenAdvice={() => setRoute({ screen: "progress", view: "recommendations" })}
            onCook={setCooking}
            onOpenNutrition={() => setRoute({ screen: "nutrition" })}
            onOpenCredits={openCredits}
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
        ) : route.section === "imports" ? (
          <>
            <Crumb to="Ajustes" onBack={() => setRoute({ screen: "settings" })} />
            <ImportsScreen />
          </>
        ) : (
          <SettingsScreen
            key={route.section ?? "profile"}
            initialSection={route.section}
            profile={state.profile}
            onSaved={(profile) => setState({ ...state, profile })}
            onOpenImports={() => setRoute({ screen: "settings", section: "imports" })}
            onClose={() => setRoute({ screen: "today" })}
          />
        )}
      </div>
      {cooking && (
        <CookLayer
          target={cooking}
          today={today}
          onExit={() => setCooking(undefined)}
          onEaten={() => {
            setCooking(undefined);
            setEaten((n) => n + 1);
            setRoute({ screen: "today" });
          }}
          onOpenCredits={openCredits}
        />
      )}
    </div>
  );
}
