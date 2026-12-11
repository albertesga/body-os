import { useEffect, useState } from "react";
import { api, errorMessage } from "../ipc/api";
import type { UserProfile } from "../ipc/bindings/UserProfile";
import { ExerciseLibraryScreen } from "../features/exercises/ExerciseLibraryScreen";
import { useExerciseLibrary } from "../features/exercises/useExerciseLibrary";
import type { AnatomyCatalog } from "../ipc/bindings/AnatomyCatalog";
import { DashboardScreen } from "../features/dashboard/DashboardScreen";
import { OnboardingWizard } from "../features/onboarding/OnboardingWizard";
import { SettingsScreen } from "../features/settings/SettingsScreen";
import { CalendarScreen } from "../features/calendar/CalendarScreen";
import { PlanScreen } from "../features/plan/PlanScreen";
import { HistoryScreen } from "../features/history/HistoryScreen";
import { AssessmentScreen } from "../features/assessment/AssessmentScreen";
import { GoalsScreen } from "../features/goals/GoalsScreen";
import { ReportsScreen } from "../features/reports/ReportsScreen";
import { ImportsScreen } from "../features/imports/ImportsScreen";
import { RecommendationsScreen } from "../features/recommendations/RecommendationsScreen";
import type { Destination } from "../ipc/bindings/Destination";
import { StartWorkoutPanel } from "../features/workout/StartWorkoutPanel";
import { WorkoutScreen } from "../features/workout/WorkoutScreen";
import type { WorkoutView } from "../ipc/bindings/WorkoutView";
import { todayIso } from "../shared/dates";
import { Sidebar, type Screen } from "./Sidebar";

type State =
  | { kind: "loading" }
  | { kind: "error"; message: string }
  | { kind: "onboarding" }
  | { kind: "ready"; profile: UserProfile; screen: Screen; libraryMuscle?: string | null; highlightId?: string | null; workoutId?: number | null; metricId?: string | null; goalId?: number | null; historyTab?: "records" | "progress"; settingsSection?: "credits" };

/** Loads the anatomy catalog (for the exercise figures) and the library on mount. */
function LibraryRoute(props: { muscle?: string | null; onShowOnMap: (id: string) => void; onOpenCredits: () => void }) {
  const lib = useExerciseLibrary();
  const [catalog, setCatalog] = useState<AnatomyCatalog>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, (e) => setError(errorMessage(e)));
  }, []);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!catalog) return <p className="loading">Cargando…</p>;
  return <ExerciseLibraryScreen lib={lib} catalog={catalog} initialMuscle={props.muscle} onShowOnMap={props.onShowOnMap} onOpenCredits={props.onOpenCredits} />;
}

/** Loads the anatomy catalog (mini maps of the volume panel) and the plan screen. */
function PlanRoute() {
  const [catalog, setCatalog] = useState<AnatomyCatalog>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, (e) => setError(errorMessage(e)));
  }, []);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!catalog) return <p className="loading">Cargando…</p>;
  return <PlanScreen catalog={catalog} />;
}

export function App(props: { today?: string }) {
  const [state, setState] = useState<State>({ kind: "loading" });
  const [active, setActive] = useState<WorkoutView | null>(null);
  const [startError, setStartError] = useState<string>();
  const today = props.today ?? todayIso();

  useEffect(() => {
    api.getUserProfile().then(
      (profile) => setState(profile ? { kind: "ready", profile, screen: "map" } : { kind: "onboarding" }),
      (e) => setState({ kind: "error", message: errorMessage(e) }),
    );
    // A session left open (app closed mid-workout) is offered back.
    api.getActiveWorkout().then(setActive, () => setActive(null));
  }, []);

  if (state.kind === "loading") return <p className="loading">Cargando…</p>;
  if (state.kind === "error")
    return (
      <main className="fatal" role="alert">
        <h1>No se puede abrir Body OS</h1>
        <p>{state.message}</p>
      </main>
    );
  if (state.kind === "onboarding")
    return <OnboardingWizard onComplete={(profile) => setState({ kind: "ready", profile, screen: "map" })} />;

  const go = (screen: Screen) => setState({ ...state, screen, libraryMuscle: null, highlightId: null, workoutId: null, metricId: null, goalId: null, historyTab: undefined, settingsSection: undefined });
  // The workout screen keeps its own copy while open: reload it on every visit.
  const goWorkout = async () => {
    try {
      setActive(await api.getActiveWorkout());
    } catch {
      setActive(null);
    }
    go("workout");
  };
  const startFromCalendar = async (entryId: number) => {
    try {
      setActive(await api.startWorkout({ type: "calendar_entry", entry_id: entryId }, today));
      setStartError(undefined);
      go("workout");
    } catch (e) {
      setStartError(errorMessage(e));
    }
  };
  // A recommendation only opens the screen where the user can act by hand.
  const openFromRecommendation = (to: Destination, targetId: string | null) => {
    if (to === "goal") setState({ ...state, screen: "goals", goalId: targetId === null ? null : Number(targetId) });
    else if (to === "assessment") setState({ ...state, screen: "assessment", metricId: targetId });
    else if (to === "history") setState({ ...state, screen: "history", workoutId: null, historyTab: targetId ? "progress" : "records" });
    else go(to);
  };
  return (
    <div className="shell">
      <Sidebar
        current={state.screen}
        name={state.profile.display_name}
        onNavigate={(screen) => (screen === "workout" ? void goWorkout() : go(screen))}
      />
      <div className="shell-main">
      {active && state.screen !== "workout" && (
        <div className="banner banner-warn resume" role="status">
          Tienes un entrenamiento en curso: {active.session.title}.{" "}
          <button type="button" className="btn btn-primary small" onClick={() => void goWorkout()}>
            Continuar
          </button>
        </div>
      )}
      {startError && (
        <p className="banner banner-error" role="alert">
          {startError}
        </p>
      )}
      {state.screen === "map" ? (
        <DashboardScreen
          key={state.highlightId ?? "map"}
          today={today}
          initialHighlightId={state.highlightId}
          onOpenLibrary={(muscle) => setState({ ...state, screen: "library", libraryMuscle: muscle, highlightId: null })}
          onCreateMetric={() => go("assessment")}
        />
      ) : state.screen === "library" ? (
        <LibraryRoute
          key={state.libraryMuscle ?? "all"}
          muscle={state.libraryMuscle}
          onShowOnMap={(id) => setState({ ...state, screen: "map", highlightId: id })}
          onOpenCredits={() => setState({ ...state, screen: "settings", settingsSection: "credits" })}
        />
      ) : state.screen === "plan" ? (
        <PlanRoute />
      ) : state.screen === "calendar" ? (
        <CalendarScreen
          today={today}
          onStartWorkout={(id) => void startFromCalendar(id)}
          onOpenWorkout={(id) => setState({ ...state, screen: "history", workoutId: id })}
        />
      ) : state.screen === "workout" ? (
        active ? (
          <WorkoutScreen
            key={active.session.id}
            initial={active}
            onClosed={(id) => {
              setActive(null);
              setState({ ...state, screen: "history", workoutId: id });
            }}
          />
        ) : (
          <StartWorkoutPanel today={today} onStarted={setActive} />
        )
      ) : state.screen === "history" ? (
        <HistoryScreen
          key={`${state.workoutId ?? "history"}-${state.historyTab ?? ""}`}
          today={today}
          initialWorkoutId={state.workoutId}
          initialTab={state.historyTab}
          onStartTraining={() => void goWorkout()}
        />
      ) : state.screen === "assessment" ? (
        <AssessmentScreen key={state.metricId ?? "assessment"} today={today} initialMetricId={state.metricId} />
      ) : state.screen === "goals" ? (
        <GoalsScreen
          key={state.goalId ?? "goals"}
          today={today}
          initialGoalId={state.goalId}
          onWorkoutStarted={(w) => {
            setActive(w);
            setState({ ...state, screen: "workout" });
          }}
          onRecordResult={(t) =>
            t.kind === "assessment" ? setState({ ...state, screen: "assessment", metricId: t.ref_id }) : void goWorkout()
          }
        />
      ) : state.screen === "reports" ? (
        <ReportsScreen today={today} />
      ) : state.screen === "recommendations" ? (
        <RecommendationsScreen today={today} onNavigate={openFromRecommendation} />
      ) : state.screen === "imports" ? (
        <ImportsScreen />
      ) : (
        <SettingsScreen
          key={state.settingsSection ?? "profile"}
          initialSection={state.settingsSection}
          profile={state.profile}
          onSaved={(profile) => setState({ ...state, profile, screen: "settings" })}
          onClose={() => go("map")}
        />
      )}
      </div>
    </div>
  );
}
