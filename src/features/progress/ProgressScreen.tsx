// Progress: in plain words, what goes up, what stays and what goes down; the chosen
// exercise over time, the body with what has been trained, one advice and the last workouts.
// Everything else is one click away.
import { useCallback, useMemo, useState } from "react";
import { api } from "../../ipc/api";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WorkoutSummary } from "../../ipc/bindings/WorkoutSummary";
import { Crumb } from "../../app/Crumb";
import { EmptyState } from "../../app/EmptyState";
import type { ProgressView, Route } from "../../app/routes";
import type { RegionStatus } from "../../ipc/bindings/RegionStatus";
import { BodyFigure } from "../../shared/BodyFigure";
import { ExerciseArt } from "../../shared/ExerciseArt";
import type { Visual } from "../../shared/pictures";
import { useLoad } from "../../shared/useLoad";
import { zoneOf } from "../../shared/zones";
import { AssessmentScreen } from "../assessment/AssessmentScreen";
import { DashboardScreen } from "../dashboard/DashboardScreen";
import { fmt } from "../dashboard/labels";
import { muscleLabel } from "../exercises/labels";
import { ProgressChart } from "../history/ProgressChart";
import { HistoryScreen } from "../history/HistoryScreen";
import { byName, WorkoutTile } from "../history/WorkoutTile";
import { AdviceWarning } from "../recommendations/AdviceWarning";
import { adviceTitle, detectedText } from "../recommendations/labels";
import type { Navigate } from "../recommendations/RecommendationCard";
import { RecommendationsScreen } from "../recommendations/RecommendationsScreen";
import { useAdviceLook } from "../recommendations/useAdviceLook";
import { ReportsScreen } from "../reports/ReportsScreen";
import { ESTIMATE_NOTE } from "../workout/labels";

const LINKS: { view: ProgressView; title: string; text: string }[] = [
  { view: "body", title: "Mi cuerpo", text: "Mapa de músculos y evolución de tus medidas" },
  { view: "history", title: "Historial", text: "Todos tus entrenamientos, para ver o corregir" },
  { view: "assessment", title: "Medirte", text: "Peso, cintura y pruebas para hacer de vez en cuando" },
  { view: "reports", title: "Informes", text: "Resumen del mes o del año, también en PDF" },
  { view: "recommendations", title: "Consejos", text: "Qué podrías cambiar según tus registros, y por qué" },
];

const NO_ADVICE: RuleRecommendation[] = [];

type Trend = "up" | "same" | "down" | "few";
const TREND_TEXT: Record<Trend, string> = { up: "Sube", same: "Se mantiene", down: "Baja", few: "Aún hay pocos datos" };
const ORDER: Trend[] = ["up", "same", "down", "few"];
export type Lift = { card: MetricCard; trend: Trend };

/** Trained lately without an estimated 1RM (bodyweight or by time): they have a chart of
 * their own but no trend, which is only computed for external loads. */
export function otherExercises(recent: WorkoutSummary[], exercises: Exercise[], shown: Lift[]): Exercise[] {
  const names = new Set(recent.flatMap((w) => w.exercises));
  const taken = new Set(shown.map((l) => l.card.ref_id));
  return exercises.filter((e) => names.has(e.name.es) && !taken.has(e.id));
}

/** Exercises with an estimated 1RM in the period, grouped as Rust classified them. */
export function lifts(d: DashboardView): Lift[] {
  const inList = (list: { card_key: string }[]) => new Set(list.map((i) => i.card_key));
  const up = inList(d.summary.improved);
  const same = inList(d.summary.maintained);
  const down = inList(d.summary.worsened);
  return d.dimensions
    .flatMap((x) => x.subdimensions.flatMap((s) => s.cards))
    .filter((c) => c.source === "training" && c.current !== null)
    .map((card): Lift => ({ card, trend: up.has(card.key) ? "up" : same.has(card.key) ? "same" : down.has(card.key) ? "down" : "few" }))
    .sort((a, b) => ORDER.indexOf(a.trend) - ORDER.indexOf(b.trend));
}

const listed = (names: string[]) => (names.length < 2 ? names.join("") : `${names.slice(0, -1).join(", ")} y ${names.at(-1)}`);

/** "Suben Press de banca y Sentadilla. Baja Remo." */
export function trendSentence(all: Lift[]): string {
  const part = (t: Trend, one: string, many: string) => {
    const names = all.filter((l) => l.trend === t).map((l) => l.card.name);
    return names.length === 0 ? [] : [`${names.length === 1 ? one : many} ${listed(names)}.`];
  };
  const parts = [...part("up", "Sube", "Suben"), ...part("same", "Se mantiene", "Se mantienen"), ...part("down", "Baja", "Bajan")];
  if (parts.length > 0) return parts.join(" ");
  return all.length > 0 ? "Todavía hay pocas sesiones para saber si subes." : "Elige un ejercicio para ver cómo cambian tus repeticiones o tu tiempo.";
}

function LiftChart(props: { exerciseId: string }) {
  const { exerciseId } = props;
  const progress = useLoad(useCallback(() => api.getExerciseProgress(exerciseId, null), [exerciseId]));
  const settings = useLoad(api.getTrainingSettings);
  if (progress.error)
    return (
      <p className="banner banner-error" role="alert">
        {progress.error}
      </p>
    );
  if (!progress.data) return <p className="loading">Cargando…</p>;
  return (
    <>
      <ProgressChart progress={progress.data} unit={settings.data?.weight_unit ?? "kg"} />
      {progress.data.external_load && <p className="muted small">{ESTIMATE_NOTE}</p>}
    </>
  );
}

/** The body with what has been trained or measured, and by name what is still waiting. */
function BodyPanel(props: { regions: RegionStatus[]; onOpen: () => void }) {
  const active = props.regions.filter((r) => r.activity === "trained" || r.activity === "assessed");
  const waiting = [...new Set(props.regions.filter((r) => r.activity === "selected-untrained").map((r) => muscleLabel(r.muscle_id).toLowerCase()))];
  const names = [...new Set(active.map((r) => muscleLabel(r.muscle_id).toLowerCase()))];
  const figure = names.length > 0 ? `En color: ${listed(names)}` : "Ningún músculo en color todavía";
  return (
    <section className="body-panel" aria-labelledby="body-title">
      <h2 id="body-title">Tu cuerpo</h2>
      <button type="button" className="body-button" aria-label={`Abrir el mapa de mi cuerpo. ${figure}.`} onClick={props.onOpen}>
        <BodyFigure painted={active} idle={props.regions} label={figure} />
      </button>
      <p>{active.length > 0 ? "En color, lo que has entrenado o medido en estos 3 meses." : "Se irá coloreando con lo que entrenes."}</p>
      {waiting.length > 0 && <p>Elegidos, sin ejercicios que los trabajen como principales en estos 3 meses: {listed(waiting)}.</p>}
    </section>
  );
}

function AdviceButton(props: { rec: RuleRecommendation; look: Visual; text: string; onOpen: () => void }) {
  const { look } = props;
  return (
    <button type="button" className="advice-button" data-zone={look.zone} onClick={props.onOpen}>
      {look.exercise && (
        <span className="thumb">
          <ExerciseArt exercise={look.exercise} decorative />
        </span>
      )}
      <span>
        <strong>{adviceTitle(props.rec)}</strong>
        <span>{props.text}</span>
        <span className="as-link">Ver qué puedes hacer</span>
      </span>
    </button>
  );
}

function Summary(props: { today: string; onOpen: (v: ProgressView) => void; onOpenWorkout: (id: number) => void; onStartTraining: () => void }) {
  const { today } = props;
  const dashboard = useLoad(useCallback(() => api.getDashboard("three-months", false, today), [today]));
  const history = useLoad(useCallback(() => api.listWorkoutHistory({ from: null, to: null, exercise_id: null, limit: 6, offset: 0 }), []));
  const library = useLoad(api.getExerciseLibrary);
  const byId = useMemo(() => new Map<string, Exercise>((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);
  const names = useMemo(() => byName(library.data?.exercises ?? []), [library.data]);
  // Optional: if the advice cannot be read, the screen goes on without it.
  const loadAdvice = useCallback(() => api.getRecommendations(today), [today]);
  const recommendations = useLoad(loadAdvice);
  const advice = recommendations.data?.items ?? NO_ADVICE;
  const settings = useLoad(api.getTrainingSettings);
  const lookOf = useAdviceLook(advice, byId, today);
  const first = advice[0];
  const [chosen, setChosen] = useState<string>();
  const all = dashboard.data ? lifts(dashboard.data) : [];
  const recent = history.data?.items ?? [];
  const others = dashboard.data ? otherExercises(recent, library.data?.exercises ?? [], all) : [];
  const shown = chosen ?? all[0]?.card.ref_id ?? others[0]?.id;
  const nothingYet = dashboard.data !== undefined && history.data !== undefined && all.length === 0 && history.data.total === 0;

  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1>Tu progreso</h1>
      </header>
      {nothingYet ? (
        <EmptyState title="Aquí verás si vas a más" action={{ label: "Ir a la sesión de hoy", onClick: props.onStartTraining }} exercise={byId.get("barbell-back-squat")}>
          Aparecerá después de tu primer entrenamiento.
        </EmptyState>
      ) : (
        <>
          {dashboard.error && (
            <p className="banner banner-error" role="alert">
              {dashboard.error}
            </p>
          )}
          {dashboard.data && (
            <div className="progress-top">
              <section aria-labelledby="lifts-title">
                <h2 id="lifts-title">Tus ejercicios, en los últimos 3 meses</h2>
                <p className="lead">{trendSentence(all)}</p>
                {all.length + others.length > 0 && (
                  <div className="lift-tabs" role="group" aria-label="Elige un ejercicio">
                    {all.map((l) => {
                      const e = byId.get(l.card.ref_id);
                      return (
                        <button key={l.card.key} type="button" data-zone={e && zoneOf(e)} aria-pressed={l.card.ref_id === shown} onClick={() => setChosen(l.card.ref_id)}>
                          {e && <ExerciseArt exercise={e} decorative />}
                          <span>{l.card.name}</span>
                          <span className="small">1RM estimado</span>
                          <span className="display">≈ {fmt(l.card.current?.value, l.card.display_unit, l.card.display_step_si)}</span>
                          <span className="small">{TREND_TEXT[l.trend]}</span>
                        </button>
                      );
                    })}
                    {others.map((e) => (
                      <button key={e.id} type="button" data-zone={zoneOf(e)} aria-pressed={e.id === shown} onClick={() => setChosen(e.id)}>
                        <ExerciseArt exercise={e} decorative />
                        <span>{e.name.es}</span>
                        <span className="small">Ver su evolución</span>
                      </button>
                    ))}
                  </div>
                )}
                {shown && <LiftChart key={shown} exerciseId={shown} />}
              </section>
              <BodyPanel regions={dashboard.data.regions} onOpen={() => props.onOpen("body")} />
            </div>
          )}
          {first && (
            <section aria-labelledby="advice-title">
              <h2 id="advice-title">Un consejo para ti</h2>
              <AdviceButton rec={first} look={lookOf(first)} text={detectedText(first, settings.data?.weight_unit ?? "kg")} onOpen={() => props.onOpen("recommendations")} />
              <AdviceWarning rule={first.rule.id} />
            </section>
          )}
          {history.error && (
            <p className="banner banner-error" role="alert">
              {history.error}
            </p>
          )}
          {recent.length > 0 && (
            <section aria-labelledby="recent-title">
              <h2 id="recent-title">Últimos entrenamientos</h2>
              <ul className="tile-grid">
                {recent.map((w) => (
                  <li key={w.id}>
                    <WorkoutTile workout={w} exercises={names} onOpen={() => props.onOpenWorkout(w.id)} />
                  </li>
                ))}
              </ul>
            </section>
          )}
        </>
      )}
      <section aria-labelledby="more-title">
        <h2 id="more-title">Ver más</h2>
        <ul className="link-tiles">
          {LINKS.map((l) => (
            <li key={l.view}>
              <button type="button" aria-label={l.title} onClick={() => props.onOpen(l.view)}>
                {l.title}
                <small>{l.text}</small>
              </button>
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}

export function ProgressScreen(props: {
  today: string;
  route: Extract<Route, { screen: "progress" }>;
  onOpen: (view: ProgressView, workoutId?: number) => void;
  onOpenLibrary: (muscle: string) => void;
  onNavigate: Navigate;
  onStartTraining: () => void;
}) {
  const { route: r, today } = props;
  if (r.view === "summary")
    return <Summary today={today} onOpen={(v) => props.onOpen(v)} onOpenWorkout={(id) => props.onOpen("history", id)} onStartTraining={props.onStartTraining} />;
  return (
    <>
      <Crumb to="Progreso" onBack={() => props.onOpen("summary")} />
      {r.view === "body" ? (
        <DashboardScreen
          key={r.highlightId ?? "body"}
          today={today}
          initialHighlightId={r.highlightId}
          onOpenLibrary={props.onOpenLibrary}
          onCreateMetric={() => props.onOpen("assessment")}
        />
      ) : r.view === "history" ? (
        <HistoryScreen
          key={`${r.workoutId ?? "history"}-${r.historyTab ?? ""}`}
          today={today}
          initialWorkoutId={r.workoutId}
          initialTab={r.historyTab}
          onStartTraining={props.onStartTraining}
        />
      ) : r.view === "assessment" ? (
        <AssessmentScreen key={r.metricId ?? "assessment"} today={today} initialMetricId={r.metricId} />
      ) : r.view === "reports" ? (
        <ReportsScreen today={today} />
      ) : (
        <RecommendationsScreen today={today} onNavigate={props.onNavigate} />
      )}
    </>
  );
}
