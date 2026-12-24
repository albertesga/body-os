// Progress: my marks and, in plain words, what goes up, what stays and what goes down; the
// chosen exercise over time, the body with what has been trained, one advice and the last workouts.
// Everything else is one click away.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api } from "../../ipc/api";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import { Crumb } from "../../app/Crumb";
import { EmptyState } from "../../app/EmptyState";
import type { ProgressView, Route } from "../../app/routes";
import type { RegionStatus } from "../../ipc/bindings/RegionStatus";
import { BodyFigure } from "../../shared/BodyFigure";
import { ExerciseArt } from "../../shared/ExerciseArt";
import type { Visual } from "../../shared/pictures";
import { useLoad } from "../../shared/useLoad";
import { AssessmentScreen } from "../assessment/AssessmentScreen";
import { DashboardScreen } from "../dashboard/DashboardScreen";
import { muscleLabel } from "../exercises/labels";
import { HistoryScreen } from "../history/HistoryScreen";
import { byName, WorkoutTile } from "../history/WorkoutTile";
import { MarkLayer } from "../marks/MarkLayer";
import { MyMarks } from "../marks/MyMarks";
import { RemovedMark, type Removed } from "../marks/RemovedMark";
import { AdviceWarning } from "../recommendations/AdviceWarning";
import { adviceTitle, detectedText } from "../recommendations/labels";
import type { Navigate } from "../recommendations/RecommendationCard";
import { RecommendationsScreen } from "../recommendations/RecommendationsScreen";
import { useAdviceLook } from "../recommendations/useAdviceLook";
import { ReportsScreen } from "../reports/ReportsScreen";

const LINKS: { view: ProgressView; title: string; text: string }[] = [
  { view: "body", title: "Mi cuerpo", text: "Mapa de músculos y evolución de tus medidas" },
  { view: "history", title: "Historial", text: "Todos tus entrenamientos, para ver o corregir" },
  { view: "assessment", title: "Medirte", text: "Peso, cintura y pruebas para hacer de vez en cuando" },
  { view: "reports", title: "Informes", text: "Resumen del mes o del año, también en PDF" },
  { view: "recommendations", title: "Consejos", text: "Qué podrías cambiar según tus registros, y por qué" },
];

const NO_ADVICE: RuleRecommendation[] = [];

type Trend = "up" | "same" | "down" | "few";
const ORDER: Trend[] = ["up", "same", "down", "few"];
export type Lift = { card: MetricCard; trend: Trend };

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
  return all.length > 0 ? "Todavía hay pocos registros para saber si subes." : "Elige un ejercicio para ver cómo cambia.";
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

const loadMarks = () => api.listExerciseMarks(null);

function Summary(props: { today: string; onOpen: (v: ProgressView) => void; onOpenWorkout: (id: number) => void; onStartTraining: () => void }) {
  const { today } = props;
  const dashboard = useLoad(useCallback(() => api.getDashboard("three-months", false, today), [today]));
  const marks = useLoad(loadMarks);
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
  const [writing, setWriting] = useState(false);
  const [removed, setRemoved] = useState<Removed>();
  const [refresh, setRefresh] = useState(0);
  const recent = history.data?.items ?? [];
  const nothingYet = marks.data !== undefined && history.data !== undefined && marks.data.length === 0 && history.data.total === 0;
  const reload = () => {
    marks.reload();
    dashboard.reload();
  };
  const changedHere = () => {
    setRemoved(undefined);
    setRefresh((n) => n + 1);
    reload();
  };
  // The button of the empty screen goes away with it: the title takes the focus.
  const title = useRef<HTMLHeadingElement>(null);
  const wasEmpty = useRef(false);
  useEffect(() => {
    if (wasEmpty.current && !nothingYet) title.current?.focus();
    wasEmpty.current = nothingYet;
  }, [nothingYet]);

  return (
    <main className="page page-pad">
      <header className="page-head">
        <h1 ref={title} tabIndex={-1}>
          Tu progreso
        </h1>
        {!nothingYet && (
          <button type="button" className="btn btn-primary" onClick={() => setWriting(true)}>
            Apuntar marca
          </button>
        )}
      </header>
      {removed && (
        <RemovedMark
          key={removed.mark.id}
          removed={removed}
          onRestored={() => {
            setChosen(removed.mark.exercise_id);
            changedHere();
            title.current?.focus();
          }}
        />
      )}
      {nothingYet ? (
        <EmptyState
          title="Aquí verás si vas a más"
          action={{ label: "Apuntar una marca", onClick: () => setWriting(true) }}
          other={{ label: "Ir a la sesión de hoy", onClick: props.onStartTraining }}
          exercise={byId.get("barbell-back-squat")}
        >
          Empieza por una marca que ya tengas. Con cada entrenamiento se irán sumando solas.
        </EmptyState>
      ) : (
        <>
          {(marks.error ?? dashboard.error) && (
            <p className="banner banner-error" role="alert">
              {marks.error ?? dashboard.error}
            </p>
          )}
          <div className="progress-top">
            <section aria-labelledby="marks-title">
              <h2 id="marks-title">Mis marcas</h2>
              {marks.data && library.data && marks.data.length === 0 && <p>Aún no tienes ninguna. Apunta la primera o registra un entrenamiento.</p>}
              {marks.data && library.data && marks.data.length > 0 && (
                <MyMarks
                  marks={marks.data}
                  byId={byId}
                  unit={settings.data?.weight_unit ?? "kg"}
                  today={today}
                  sentence={dashboard.data ? trendSentence(lifts(dashboard.data)) : ""}
                  chosen={chosen}
                  onChoose={setChosen}
                  refreshKey={refresh}
                  onChanged={() => {
                    setRemoved(undefined);
                    reload();
                  }}
                  onRemoved={setRemoved}
                />
              )}
            </section>
            {dashboard.data && <BodyPanel regions={dashboard.data.regions} onOpen={() => props.onOpen("body")} />}
          </div>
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
      {writing && (
        <MarkLayer
          byId={byId}
          today={today}
          onSaved={(m) => {
            setWriting(false);
            setChosen(m.exercise_id);
            changedHere();
          }}
          onClose={() => setWriting(false)}
        />
      )}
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
