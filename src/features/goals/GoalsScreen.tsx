import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PerformanceTemplate } from "../../ipc/bindings/PerformanceTemplate";
import type { SkillCategory } from "../../ipc/bindings/SkillCategory";
import type { SkillLevel } from "../../ipc/bindings/SkillLevel";
import type { SkillDef } from "../../ipc/bindings/SkillDef";
import type { TargetRef } from "../../ipc/bindings/TargetRef";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { formatDay } from "../assessment/labels";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { useLoad } from "../../shared/useLoad";
import { ChallengePath } from "./ChallengePath";
import { GoalDetailView, GoalPath } from "./GoalDetailView";
import { CATEGORY_LABELS, LEVEL_LABELS, PRIORITY_LABELS, STATUS_LABELS, instantText, levelText, nextText, remainingText } from "./labels";
import { NewGoalForm } from "./NewGoalForm";
import { goalVisual, mainGoal, skillVisual, templateVisual, type Visual } from "./visual";

type View = { kind: "list" } | { kind: "new"; initial?: { skill: SkillDef } | { template: PerformanceTemplate } } | { kind: "detail"; detail: GoalDetail };

function GoalCard(props: { s: GoalSummary; look: Visual; onOpen: () => void }) {
  const { s, look } = props;
  const g = s.goal;
  const level = levelText(s);
  const next = nextText(s);
  const isOpen = g.status === "active" || g.status === "paused";
  return (
    <li className="goal-card" data-status={g.status} data-zone={look.zone}>
      <button type="button" className="goal-card-head" onClick={props.onOpen} aria-label={`Abrir ${g.title}`}>
        {look.exercise && (
          <span className="thumb">
            <ExerciseArt exercise={look.exercise} decorative />
          </span>
        )}
        <span className="goal-card-body">
          <span className="goal-card-title">
            {g.title}
            {g.status === "paused" && <span className="tag">{STATUS_LABELS.paused}</span>}
          </span>
          {g.status !== "completed" && <GoalPath s={s} />}
          <span className="goal-card-facts small">
            {isOpen && s.remaining.total_phases > 0 && (
              <span>
                {remainingText(s.remaining)}
                {s.skill && s.progress_pct !== null && ` · ${Math.round(s.progress_pct)} %`}
              </span>
            )}
            {isOpen && <span>Prioridad {PRIORITY_LABELS[g.priority].toLowerCase()}</span>}
            {level && g.status !== "completed" && <span>Vas por: {level}</span>}
            {g.kind !== "skill" && s.target_name && <span>{s.target_name}</span>}
            {next && g.status !== "completed" && <span>Lo siguiente: {next}</span>}
            {g.status === "completed" && g.completed_at && <span>Completado {instantText(g.completed_at)}</span>}
            {s.due_date && g.status !== "completed" && <span>Fecha {formatDay(s.due_date)}</span>}
          </span>
        </span>
      </button>
    </li>
  );
}

/** The goal that matters most, big: what it is, how far it is and what comes next. */
function GoalHero(props: { s: GoalSummary; look: Visual; onOpen: () => void }) {
  const { s, look } = props;
  const next = nextText(s);
  return (
    <button type="button" className="goal-hero" data-zone={look.zone} aria-label={`Abrir ${s.goal.title}`} onClick={props.onOpen}>
      <span className="goal-hero-text">
        <span className="display">{s.goal.title}</span>
        <span>
          {remainingText(s.remaining)}
          {s.progress_pct !== null && ` · ${Math.round(s.progress_pct)} %`}
        </span>
        <GoalPath s={s} />
        {next && <span>Lo siguiente: {next}</span>}
      </span>
      {look.exercise && <ExerciseArt exercise={look.exercise} moving />}
    </button>
  );
}

type Shelf = SkillCategory | "performance" | "all";
const LEVELS: SkillLevel[] = ["beginner", "intermediate", "advanced"];
const SHELVES: Shelf[] = ["all", "calisthenics", "mobility", "movement", "performance"];

/** Challenges and measurable goals as pictures; the ones already active open their detail. */
function Catalogue(props: {
  catalog: GoalCatalog;
  byId: ReadonlyMap<string, Exercise>;
  open: GoalSummary[];
  onSkill: (s: SkillDef) => void;
  onTemplate: (t: PerformanceTemplate) => void;
  onGoal: (id: number) => void;
}) {
  const { catalog, byId } = props;
  const [shelf, setShelf] = useState<Shelf>("all");
  // Easiest first: a beginner finds where to start without searching.
  const skills = catalog.skills
    .filter((s) => shelf === "all" || s.category === shelf)
    .sort((a, b) => LEVELS.indexOf(a.level) - LEVELS.indexOf(b.level));
  const templates = shelf === "all" || shelf === "performance" ? catalog.performance_templates : [];
  if (catalog.skills.length === 0 && catalog.performance_templates.length === 0) return null;
  const tile = (key: string, name: string, note: string, look: Visual, onClick: () => void, active: boolean) => (
    <li key={key}>
      <button type="button" className="tile" data-zone={look.zone} aria-label={active ? `${name}, ya es tu objetivo` : name} onClick={onClick}>
        {look.exercise && <ExerciseArt exercise={look.exercise} decorative />}
        <span className="tile-name">{name}</span>
        <span className="tile-note">{note}</span>
        {active && <span className="badge">En marcha</span>}
      </button>
    </li>
  );
  return (
    <section aria-labelledby="catalogue-title">
      <header className="page-head">
        <h2 id="catalogue-title">Elige un reto</h2>
        <div className="segmented" role="radiogroup" aria-label="Tipo de reto">
          {SHELVES.map((c) => (
            <button key={c} type="button" role="radio" aria-checked={shelf === c} onClick={() => setShelf(c)}>
              {c === "all" ? "Todos" : c === "performance" ? "Marcas" : CATEGORY_LABELS[c]}
            </button>
          ))}
        </div>
      </header>
      <ul className="tile-grid" aria-label="Retos disponibles">
        {skills.map((s) => {
          const active = props.open.find((g) => g.goal.skill_id === s.id);
          return tile(
            s.id,
            s.name.es,
            `${LEVEL_LABELS[s.level]}, ${s.stages.length} fases`,
            skillVisual(s, byId),
            () => (active ? props.onGoal(active.goal.id) : props.onSkill(s)),
            active !== undefined,
          );
        })}
        {templates.map((t) => {
          // With several options (an exercise or a test), the others can still be started.
          const taken = props.open.filter((g) => t.options.some((o) => o.ref_id === g.goal.target_ref?.ref_id));
          const active = taken.length >= t.options.length ? taken[0] : undefined;
          return tile(
            `t-${t.id}`,
            t.name.es,
            "Tú pones la marca",
            templateVisual(t, byId),
            () => (active ? props.onGoal(active.goal.id) : props.onTemplate(t)),
            active !== undefined,
          );
        })}
      </ul>
    </section>
  );
}

/** Goals: the main one big, the rest below, and a visual catalogue to start another. The
 * detail and the form for own goals open on top. No points, streaks or rankings. */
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
  const [challenge, setChallenge] = useState<SkillDef>();
  const library = useLoad(api.getExerciseLibrary);
  const byId = useMemo(() => new Map((library.data?.exercises ?? []).map((e) => [e.id, e])), [library.data]);

  const load = useCallback(() => {
    api.listGoals(props.today).then(
      (all) => {
        setGoals(all);
        setError(undefined);
      },
      (e) => setError(errorMessage(e)),
    );
  }, [props.today]);
  useEffect(() => {
    load();
    api.getGoalCatalog().then(setCatalog, (e) => setError(errorMessage(e)));
  }, [load]);

  async function open(id: number) {
    setError(undefined);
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

  const failed = error && (
    <p className="banner banner-error" role="alert">
      {error}
    </p>
  );
  if (!goals || !catalog)
    return (
      failed && (
        <main className="page page-pad">
          <h1>Objetivos</h1>
          {failed}
        </main>
      )) || <p className="loading">Cargando…</p>;

  if (view.kind === "new")
    return (
      <main className="goals">
        <NewGoalForm
          catalog={catalog}
          today={props.today}
          initial={view.initial}
          onCancel={() => setView({ kind: "list" })}
          onCreated={(d) => {
            load();
            setView({ kind: "detail", detail: d });
          }}
        />
      </main>
    );
  if (view.kind === "detail")
    return (
      <main className="goals">
        <GoalDetailView
          detail={view.detail}
          byId={byId}
          visual={goalVisual(view.detail.summary.goal, catalog, byId)}
          today={props.today}
          onWorkoutStarted={props.onWorkoutStarted}
          onChange={(d) => setView({ kind: "detail", detail: d })}
          onBack={() => {
            load();
            setView({ kind: "list" });
          }}
          onRecordResult={props.onRecordResult}
        />
      </main>
    );

  const openGoals = goals.filter((g) => g.goal.status === "active" || g.goal.status === "paused");
  const completed = goals
    .filter((g) => g.goal.status === "completed")
    .sort((a, b) => (b.goal.completed_at ?? "").localeCompare(a.goal.completed_at ?? ""));
  const abandoned = goals.filter((g) => g.goal.status === "abandoned");

  const main = mainGoal(openGoals);
  const others = openGoals.filter((g) => g !== main);
  const card = (s: GoalSummary) => <GoalCard key={s.goal.id} s={s} look={goalVisual(s.goal, catalog, byId)} onOpen={() => void open(s.goal.id)} />;

  return (
    <main className="page page-pad goals-page">
      <header className="page-head">
        <h1>Objetivos</h1>
        <button type="button" className="btn btn-ghost" onClick={() => setView({ kind: "new" })}>
          Crear uno a mi medida
        </button>
      </header>
      {failed}
      {openGoals.length === 0 && <p className="lead">Aún no tienes objetivos. Elige un reto y te guiamos fase a fase.</p>}
      {main && <GoalHero s={main} look={goalVisual(main.goal, catalog, byId)} onOpen={() => void open(main.goal.id)} />}
      {others.length > 0 && (
        <section aria-label="Otros objetivos">
          <ul className="goal-grid">{others.map(card)}</ul>
        </section>
      )}
      <Catalogue
        catalog={catalog}
        byId={byId}
        open={openGoals}
        onSkill={setChallenge}
        onTemplate={(template) => setView({ kind: "new", initial: { template } })}
        onGoal={(id) => void open(id)}
      />
      {completed.length > 0 && (
        <section aria-label="Retos completados">
          <h2>Conseguidos</h2>
          <ul className="goal-grid">{completed.map(card)}</ul>
        </section>
      )}
      {abandoned.length > 0 && (
        <details className="fold">
          <summary>Abandonados ({abandoned.length})</summary>
          <ul className="goal-grid">{abandoned.map(card)}</ul>
        </details>
      )}
      {challenge && (
        <ChallengePath
          skill={challenge}
          byId={byId}
          today={props.today}
          onClose={() => setChallenge(undefined)}
          onCustomize={() => {
            setChallenge(undefined);
            setView({ kind: "new", initial: { skill: challenge } });
          }}
          onCreated={(detail) => {
            setChallenge(undefined);
            load();
            setView({ kind: "detail", detail });
          }}
        />
      )}
    </main>
  );
}
