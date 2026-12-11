import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { TargetRef } from "../../ipc/bindings/TargetRef";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { formatDay } from "../assessment/labels";
import { GoalDetailView, ProgressBar } from "./GoalDetailView";
import { CATEGORY_LABELS, CATEGORY_ORDER, KIND_LABELS, PRIORITY_LABELS, STATUS_LABELS, instantText, levelText, nextText, remainingText } from "./labels";
import { NewGoalForm } from "./NewGoalForm";
import { EmptyState } from "../../app/EmptyState";

type View = { kind: "list" } | { kind: "new" } | { kind: "detail"; detail: GoalDetail };

function GoalCard(props: { s: GoalSummary; onOpen: () => void }) {
  const { s } = props;
  const g = s.goal;
  const level = levelText(s);
  const next = nextText(s);
  return (
    <li className="goal-card" data-status={g.status}>
      <button type="button" className="goal-card-head" onClick={props.onOpen} aria-label={`Abrir ${g.title}`}>
        <span className="goal-card-title">
          {g.title}
          <span className="tag">{KIND_LABELS[g.kind]}</span>
          {g.status === "paused" && <span className="tag">{STATUS_LABELS.paused}</span>}
          <span className="tag" data-priority={g.priority}>
            {PRIORITY_LABELS[g.priority]}
          </span>
        </span>
        <ProgressBar pct={s.progress_pct} label={`Progreso de ${g.title}`} />
        <span className="goal-card-facts small">
          {level && <span>Nivel: {level}</span>}
          {g.kind !== "skill" && s.target_name && <span>{s.target_name}</span>}
          {next && <span>Próximo hito: {next}</span>}
          {g.status !== "completed" && g.status !== "abandoned" && s.remaining.current_phase !== null && <span>{remainingText(s.remaining)}</span>}
          {g.status === "completed" && g.completed_at && <span>Completado {instantText(g.completed_at)}</span>}
          {s.due_date && g.status !== "completed" && <span>Fecha {formatDay(s.due_date)}</span>}
        </span>
      </button>
    </li>
  );
}

/** Goals: list by category (active and paused), completed challenges and abandoned
 * goals, a new-goal form and the detail of one goal. No points, streaks or rankings. */
export function GoalsScreen(props: {
  today: string;
  onRecordResult?: (t: TargetRef) => void;
  initialGoalId?: number | null;
  onWorkoutStarted?: (w: WorkoutView) => void;
}) {
  const [goals, setGoals] = useState<GoalSummary[]>();
  const [catalog, setCatalog] = useState<GoalCatalog>();
  const [view, setView] = useState<View>({ kind: "list" });
  const [error, setError] = useState<string>();

  const load = useCallback(() => {
    api.listGoals(props.today).then(setGoals, (e) => setError(errorMessage(e)));
  }, [props.today]);
  useEffect(() => {
    load();
    api.getGoalCatalog().then(setCatalog, (e) => setError(errorMessage(e)));
  }, [load]);

  async function open(id: number) {
    try {
      setView({ kind: "detail", detail: await api.getGoal(id, props.today) });
    } catch (e) {
      setError(errorMessage(e));
    }
  }
  // Opened from a recommendation: show that goal's detail once.
  const initialGoalId = props.initialGoalId;
  useEffect(() => {
    if (initialGoalId == null) return;
    api.getGoal(initialGoalId, props.today).then((detail) => setView({ kind: "detail", detail }), (e) => setError(errorMessage(e)));
  }, [initialGoalId, props.today]);

  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!goals || !catalog) return <p className="loading">Cargando…</p>;

  if (view.kind === "new")
    return (
      <div className="goals">
        <NewGoalForm
          catalog={catalog}
          today={props.today}
          onCancel={() => setView({ kind: "list" })}
          onCreated={(d) => {
            load();
            setView({ kind: "detail", detail: d });
          }}
        />
      </div>
    );
  if (view.kind === "detail")
    return (
      <div className="goals">
        <GoalDetailView
          detail={view.detail}
          today={props.today}
          onWorkoutStarted={props.onWorkoutStarted}
          onChange={(d) => setView({ kind: "detail", detail: d })}
          onBack={() => {
            load();
            setView({ kind: "list" });
          }}
          onRecordResult={props.onRecordResult}
        />
      </div>
    );

  const openGoals = goals.filter((g) => g.goal.status === "active" || g.goal.status === "paused");
  const completed = goals
    .filter((g) => g.goal.status === "completed")
    .sort((a, b) => (b.goal.completed_at ?? "").localeCompare(a.goal.completed_at ?? ""));
  const abandoned = goals.filter((g) => g.goal.status === "abandoned");

  return (
    <div className="goals">
      <div className="panel-head">
        <div>
          <h1>Objetivos</h1>
          <p className="muted small">Habilidades, progresiones y objetivos de rendimiento. Sin puntos ni rankings: solo tu camino.</p>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => setView({ kind: "new" })}>
          Nuevo objetivo
        </button>
      </div>
      {openGoals.length === 0 && (
        <EmptyState title="Aún no tienes objetivos" action={{ label: "Nuevo objetivo", onClick: () => setView({ kind: "new" }) }}>
          No tienes objetivos activos. Crea uno a partir de una habilidad, una métrica o con tus propios valores.
        </EmptyState>
      )}
      {CATEGORY_ORDER.map((c) => {
        const list = openGoals.filter((g) => g.goal.category === c);
        if (list.length === 0) return null;
        return (
          <section key={c} aria-label={CATEGORY_LABELS[c]}>
            <h2 className="goals-cat">{CATEGORY_LABELS[c]}</h2>
            <ul className="goal-grid">
              {list.map((s) => (
                <GoalCard key={s.goal.id} s={s} onOpen={() => void open(s.goal.id)} />
              ))}
            </ul>
          </section>
        );
      })}
      <section aria-label="Retos completados">
        <h2 className="goals-cat">Retos completados</h2>
        {completed.length === 0 ? (
          <p className="muted small">Cuando completes un objetivo aparecerá aquí con su historial.</p>
        ) : (
          <ul className="goal-grid">
            {completed.map((s) => (
              <GoalCard key={s.goal.id} s={s} onOpen={() => void open(s.goal.id)} />
            ))}
          </ul>
        )}
      </section>
      {abandoned.length > 0 && (
        <details className="missing">
          <summary>Abandonados ({abandoned.length})</summary>
          <ul className="goal-grid">
            {abandoned.map((s) => (
              <GoalCard key={s.goal.id} s={s} onOpen={() => void open(s.goal.id)} />
            ))}
          </ul>
        </details>
      )}
    </div>
  );
}
