import { useEffect, useRef, useState, type FormEvent, type ReactNode } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { GoalAttempt } from "../../ipc/bindings/GoalAttempt";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { GoalMedia } from "../../ipc/bindings/GoalMedia";
import type { GoalPriority } from "../../ipc/bindings/GoalPriority";
import type { GoalStatus } from "../../ipc/bindings/GoalStatus";
import type { TargetRef } from "../../ipc/bindings/TargetRef";
import { formatBytes, formatNumber, parseNumber } from "../../shared/units";
import { formatDay, toUnit } from "../assessment/labels";
import { HistoryChart } from "../dashboard/HistoryChart";
import { TARGET_STATE_LABELS } from "../dashboard/labels";
import { AttemptForm } from "./AttemptForm";
import {
  CATEGORY_LABELS,
  KIND_LABELS,
  METADATA_NOTE,
  NO_SOURCE,
  PRACTICE_NOTE,
  PRIORITY_LABELS,
  STATUS_LABELS,
  AFTER_DUE_NOTE,
  ESTIMATE_NOTE,
  estimateText,
  eventText,
  fromUnit,
  instantText,
  levelText,
  nextText,
  remainingText,
  unmetText,
  valueText,
} from "./labels";
import { StageEditor, newKey, toStageInputs, type EditableStage } from "./StageEditor";
import { PhaseList } from "./PhaseList";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PhaseRef } from "../../ipc/bindings/PhaseRef";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import type { Visual } from "./visual";

type Busy = (f: () => Promise<GoalDetail | void>) => Promise<void>;

function ProgressBar(props: { pct: number | null; label: string }) {
  if (props.pct === null) return <span className="muted">—</span>;
  return (
    <span className="progress" role="progressbar" aria-label={props.label} aria-valuemin={0} aria-valuemax={100} aria-valuenow={props.pct}>
      <span className="progress-fill" style={{ width: `${props.pct}%` }} />
      <span className="progress-text">{props.pct} %</span>
    </span>
  );
}

/** The way of a goal: one block per phase of a challenge, or the share of a numeric goal. */
export function GoalPath(props: { s: GoalSummary }) {
  const { s } = props;
  if (!s.skill) return s.progress_pct === null ? null : <ProgressBar pct={s.progress_pct} label={`Progreso de ${s.goal.title}`} />;
  const done = s.skill.reached;
  return (
    <span className="path" role="progressbar" aria-label={`Progreso de ${s.goal.title}`} aria-valuemin={0} aria-valuemax={s.skill.total} aria-valuenow={done} aria-valuetext={`${done} de ${s.skill.total} fases`}>
      {Array.from({ length: s.skill.total }, (_, i) => (
        <span key={i} data-done={i < done || undefined} />
      ))}
    </span>
  );
}

export { ProgressBar };

function MediaItem(props: { m: GoalMedia; base: string; open: boolean; run: Busy; today: string }) {
  const { m } = props;
  const [confirm, setConfirm] = useState(false);
  return (
    <figure className="media-item">
      {!m.available ? (
        <p className="muted small">Archivo no disponible</p>
      ) : m.kind === "photo" ? (
        <img src={`${props.base}${m.id}`} alt="Foto del intento" loading="lazy" />
      ) : (
        <video src={`${props.base}${m.id}`} controls preload="metadata" aria-label="Vídeo del intento" />
      )}
      <figcaption className="muted small">
        {m.kind === "photo" ? "Foto" : "Vídeo"} · {formatBytes(m.size_bytes)}
        {(props.open || !m.available) &&
          (confirm ? (
            <>
              {" "}
              <button type="button" className="btn btn-ghost small" onClick={() => void props.run(() => api.deleteGoalMedia(m.id, props.today))}>
                Confirmar quitar
              </button>
              <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(false)}>
                No
              </button>
            </>
          ) : (
            <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(true)}>
              Quitar
            </button>
          ))}
      </figcaption>
    </figure>
  );
}

function AttemptItem(props: { a: GoalAttempt; detail: GoalDetail; open: boolean; run: Busy; today: string; onMediaError: (m: string) => void }) {
  const { a, detail } = props;
  const [confirm, setConfirm] = useState(false);
  const stage = detail.stages.find((s) => s.id === a.stage_id);
  const parts: string[] = [];
  if (stage) parts.push(stage.name);
  if (detail.summary.goal.kind === "skill") parts.push(a.success ? "logrado" : "no logrado");
  if (a.duration_s !== null) parts.push(`${formatNumber(a.duration_s)} s`);
  if (a.value_si !== null)
    parts.push(detail.summary.goal.kind === "skill" ? `${formatNumber(a.value_si)} reps` : valueText(detail.summary, a.value_si));
  async function attach() {
    try {
      const m = await api.attachGoalMedia(a.id);
      if (m) await props.run(() => api.getGoal(detail.summary.goal.id, props.today));
    } catch (e) {
      props.onMediaError(errorMessage(e));
    }
  }
  return (
    <li className="attempt-item">
      <div className="attempt-head">
        <strong>{instantText(a.performed_at)}</strong>
        <span>{parts.join(" · ")}</span>
        {a.practice && <span className="tag">{PRACTICE_NOTE}</span>}
      </div>
      {a.notes && <p className="attempt-notes">{a.notes}</p>}
      {a.media.length > 0 && (
        <div className="media-grid">
          {a.media.map((m) => (
            <MediaItem key={m.id} m={m} base={detail.media_base} open={props.open} run={props.run} today={props.today} />
          ))}
        </div>
      )}
      {props.open && (
        <div className="row">
          {a.media.length < 5 && (
            <button type="button" className="btn btn-ghost small" onClick={() => void attach()} title={METADATA_NOTE}>
              Añadir foto o vídeo
            </button>
          )}
          {confirm ? (
            <>
              <span className="small">¿Borrar el intento y sus archivos?</span>
              <button type="button" className="btn btn-ghost small" onClick={() => void props.run(() => api.deleteGoalAttempt(a.id, props.today))}>
                Sí, borrar
              </button>
              <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(false)}>
                No
              </button>
            </>
          ) : (
            <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(true)}>
              Borrar intento
            </button>
          )}
        </div>
      )}
    </li>
  );
}

function DetailsForm(props: { detail: GoalDetail; today: string; run: Busy; onDone: () => void }) {
  const s = props.detail.summary;
  const unit = s.display_unit;
  const show = (si: number | null) => (si === null || !unit ? "" : String(toUnit(si, unit)).replace(".", ","));
  const [title, setTitle] = useState(s.goal.title);
  const [priority, setPriority] = useState<GoalPriority>(s.goal.priority);
  const [due, setDue] = useState(s.due_date ?? "");
  const [target, setTarget] = useState(show(s.target_si));
  const [error, setError] = useState<string>();
  async function submit(e: FormEvent) {
    e.preventDefault();
    const t = parseNumber(target);
    if (t === undefined) return setError("El objetivo debe ser un número.");
    const target_si = s.goal.kind === "skill" || t === null || !unit ? null : fromUnit(t, unit);
    await props.run(async () => {
      const d = await api.updateGoal(s.goal.id, { title, priority, due_date: due || null, target_si }, props.today);
      props.onDone();
      return d;
    });
  }
  return (
    <form className="target-form" onSubmit={(e) => void submit(e)} aria-label="Editar objetivo">
      <label>
        Título
        <input value={title} maxLength={120} onChange={(e) => setTitle(e.target.value)} />
      </label>
      <label>
        Prioridad
        <select value={priority} onChange={(e) => setPriority(e.target.value as GoalPriority)}>
          {(["high", "medium", "low"] as const).map((p) => (
            <option key={p} value={p}>
              {PRIORITY_LABELS[p]}
            </option>
          ))}
        </select>
      </label>
      <label>
        Fecha objetivo
        <input type="date" value={due} min={props.today} onChange={(e) => setDue(e.target.value)} />
      </label>
      {s.goal.kind !== "skill" && unit && (
        <label>
          Meta ({unit === "cm" ? "cm" : unit})
          <input inputMode="decimal" value={target} onChange={(e) => setTarget(e.target.value)} />
        </label>
      )}
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="row">
        <button type="submit" className="btn btn-primary">
          Guardar
        </button>
        <button type="button" className="btn btn-ghost" onClick={props.onDone}>
          Cancelar
        </button>
      </div>
      {s.goal.kind === "performance" && <p className="muted small">Es el mismo objetivo de Mi cuerpo: el anterior queda en el historial.</p>}
    </form>
  );
}

/** A form that opens far from the button that asked for it: brought into view, with the focus. */
function Reveal(props: { children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.scrollIntoView?.({ block: "nearest" });
    ref.current?.querySelector<HTMLElement>("input, select, textarea, button")?.focus({ preventScroll: true });
  }, []);
  return <div ref={ref}>{props.children}</div>;
}

/** One goal: level, next milestone, progression ladder, milestones, chart, attempts with
 * media, and the full history. Completed goals stay here, read-only until reopened. */
export function GoalDetailView(props: {
  detail: GoalDetail;
  today: string;
  onChange: (d: GoalDetail) => void;
  onBack: () => void;
  onRecordResult?: (t: TargetRef) => void;
  onWorkoutStarted?: (w: WorkoutView) => void;
  /** Library, to draw the goal and its exercises. */
  byId?: ReadonlyMap<string, Exercise>;
  visual?: Visual;
}) {
  const { detail, today } = props;
  const s = detail.summary;
  const g = s.goal;
  const open = g.status === "active" || g.status === "paused";
  const [panel, setPanel] = useState<"none" | "attempt" | "edit" | "stages" | "milestones">("none");
  const [attemptStage, setAttemptStage] = useState<number | null>(null);
  const [stages, setStages] = useState<EditableStage[]>([]);
  const [milestones, setMilestones] = useState("");
  const [error, setError] = useState<string>();
  const [notice, setNotice] = useState<string>();

  const run: Busy = async (f) => {
    setError(undefined);
    try {
      const d = await f();
      if (d) props.onChange(d);
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  const train = (key: PhaseRef) => run(async () => props.onWorkoutStarted?.(await api.startWorkout({ type: "goal_phase", goal_id: g.id, phase: key }, today)));
  const status = (st: GoalStatus) => run(() => api.setGoalStatus(g.id, st, today));
  // One main action: training the current phase, when there is something to train.
  const phase = open ? detail.phases.find((v) => v.phase.state === "current" && v.can_train)?.phase : undefined;
  const canTrain = phase !== undefined;
  const level = levelText(s);
  const next = nextText(s);
  const unit = s.display_unit;
  const reachedMilestones = detail.milestones.filter((m) => m.reached_at);
  const history = [
    ...detail.events.map((e) => ({ at: e.at, text: eventText(e, unit), key: `e${e.id}-${e.at}-${e.kind}` })),
    ...reachedMilestones.map((m) => ({ at: m.reached_at!, text: `Hito alcanzado: ${valueText(s, m.milestone.value_si)}`, key: `m${m.milestone.id}` })),
  ].sort((a, b) => a.at.localeCompare(b.at));

  return (
    <article className="goal-detail" aria-label={g.title}>
      <p className="crumb">
        <button type="button" className="btn-text" onClick={props.onBack}>
          ‹ Objetivos
        </button>
      </p>
      <header className="goal-hero" data-zone={props.visual?.zone ?? "core"}>
        <div className="goal-hero-text">
          <h1>{g.title}</h1>
          <p>
            {g.status === "active" ? "" : `${STATUS_LABELS[g.status]}${g.completed_at ? ` el ${instantText(g.completed_at)}` : ""}. `}
            {open && s.remaining.total_phases > 0 ? remainingText(s.remaining) : ""}
          </p>
          <GoalPath s={s} />
          {next && open && <p>Lo siguiente: {next}</p>}
          {phase && (
            <div className="row">
              <button type="button" className="btn btn-on btn-xl" onClick={() => void train(phase.key)}>
                Entrenar la fase {phase.position}
              </button>
            </div>
          )}
          {props.visual?.exercise && props.visual.exercise.name.es !== detail.skill_def?.name.es && props.visual.exercise.id !== g.target_ref?.ref_id && <p className="small">En la imagen: {props.visual.exercise.name.es}.</p>}
        </div>
        {props.visual?.exercise && <ExerciseArt exercise={props.visual.exercise} moving />}
      </header>

      {s.suggest_complete && (
        <div className="banner banner-ok" role="status">
          {g.kind === "skill" ? "Has logrado la última etapa." : "Has alcanzado el objetivo."} ¿Lo marcas como completado?{" "}
          <button type="button" className="btn btn-primary small" onClick={() => void status("completed")}>
            Marcar como completado
          </button>
        </div>
      )}
      {g.kind === "performance" && !s.has_active_target && (
        <p className="banner banner-warn" role="status">
          Sin meta activa. Pon una nueva en «Editar».
        </p>
      )}
      {notice && (
        <p className="banner banner-ok" role="status">
          {notice}
        </p>
      )}
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}

      <div className="row actions" role="toolbar" aria-label="Acciones del objetivo">
        {open && g.kind === "performance" && g.target_ref && props.onRecordResult && (
          <button type="button" className={canTrain ? "btn" : "btn btn-primary btn-xl"} onClick={() => props.onRecordResult!(g.target_ref!)}>
            {detail.measurement ? "Apuntar medida" : "Registrar resultado"}
          </button>
        )}
        {!open && (
          <button type="button" className="btn" onClick={() => void status("active")}>
            Reabrir
          </button>
        )}
        {open && (
          <details className="entry-more">
            <summary>Editar o cerrar el objetivo</summary>
            <div className="row">
              <button type="button" className="btn btn-ghost" onClick={() => setPanel(panel === "edit" ? "none" : "edit")}>
                Editar
              </button>
              {g.status === "active" && (
                <button type="button" className="btn btn-ghost" onClick={() => void status("paused")}>
                  Pausar
                </button>
              )}
              {g.status === "paused" && (
                <button type="button" className="btn btn-ghost" onClick={() => void status("active")}>
                  Reanudar
                </button>
              )}
              {!s.suggest_complete && (
                <button type="button" className="btn btn-ghost" onClick={() => void status("completed")}>
                  Marcar como completado
                </button>
              )}
              <button type="button" className="btn btn-ghost" onClick={() => void status("abandoned")}>
                Abandonar
              </button>
            </div>
          </details>
        )}
      </div>

      {panel === "attempt" && (
        <Reveal key={attemptStage ?? "any"}>
          <AttemptForm
            detail={detail}
            today={today}
            initialStageId={attemptStage}
            onCancel={() => setPanel("none")}
            onRecordResult={g.target_ref && props.onRecordResult ? () => props.onRecordResult!(g.target_ref!) : undefined}
            onSaved={(r) => {
              props.onChange(r.detail);
              setPanel("none");
              setNotice(
                r.outcome.unmet
                  ? `Intento guardado. La etapa sigue pendiente: ${unmetText(r.outcome.unmet)}.`
                  : r.outcome.reaches_stage
                    ? "Intento guardado. Etapa lograda."
                    : "Intento guardado.",
              );
            }}
          />
        </Reveal>
      )}
      {panel === "edit" && <DetailsForm detail={detail} today={today} run={run} onDone={() => setPanel("none")} />}

      {g.kind === "skill" && (
        <section className="ladder-section" aria-label="Progresión">
          <h2>Fases</h2>
          <p className="source-note small">{detail.skill_def?.source ? `Fuente: ${detail.skill_def.source}` : detail.skill_def ? NO_SOURCE : "Progresión propia"}</p>
          {panel === "stages" ? (
            <>
              <StageEditor stages={stages} onChange={setStages} />
              <div className="row">
                <button
                  type="button"
                  className="btn btn-primary small"
                  onClick={() =>
                    void run(async () => {
                      const d = await api.setGoalStages(g.id, toStageInputs(stages), today);
                      setPanel("none");
                      return d;
                    })
                  }
                >
                  Guardar progresión
                </button>
                <button type="button" className="btn btn-ghost small" onClick={() => setPanel("none")}>
                  Cancelar
                </button>
              </div>
            </>
          ) : (
            <PhaseList
              detail={detail}
              today={today}
              open={open}
              run={run}
              onAttempt={(stageId) => {
                setAttemptStage(stageId);
                setPanel("attempt");
              }}
              byId={props.byId}
              zone={props.visual?.zone}
              onWorkoutStarted={props.onWorkoutStarted}
            />
          )}
          {open && panel !== "stages" && (
            <button
              type="button"
              className="btn"
              onClick={() => {
                setStages(detail.stages.map((st) => ({ id: st.id, name: st.name, criterion: st.criterion, reached: !!st.reached_at, key: newKey() })));
                setPanel("stages");
              }}
            >
              Editar progresión
            </button>
          )}
        </section>
      )}

      {g.kind !== "skill" && (
        <section aria-label="Hitos y evolución">
          <div className="panel-head">
            <h2>Hitos</h2>
            {open && panel !== "milestones" && (
              <button
                type="button"
                className="btn btn-ghost small"
                onClick={() => {
                  setMilestones(detail.milestones.map((m) => formatNumber(unit ? toUnit(m.milestone.value_si, unit) : m.milestone.value_si)).join("; "));
                  setPanel("milestones");
                }}
              >
                Editar hitos
              </button>
            )}
          </div>
          {panel === "milestones" ? (
            <div className="row">
              <input aria-label="Hitos separados por punto y coma" value={milestones} onChange={(e) => setMilestones(e.target.value)} />
              <button
                type="button"
                className="btn btn-primary small"
                onClick={() => {
                  const vals = milestones
                    .split(";")
                    .map((p) => parseNumber(p))
                    .filter((v): v is number => typeof v === "number")
                    .map((v) => (unit ? fromUnit(v, unit) : v));
                  void run(async () => {
                    const d = await api.setGoalMilestones(g.id, vals, today);
                    setPanel("none");
                    return d;
                  });
                }}
              >
                Guardar hitos
              </button>
            </div>
          ) : detail.milestones.length === 0 ? (
            <p className="muted small">Sin hitos intermedios.</p>
          ) : (
            <ol className="ladder">
              {detail.milestones.map((m) => (
                <li key={m.milestone.id} data-state={m.reached_at ? "reached" : m.milestone.value_si === s.next_milestone_si ? "next" : "pending"}>
                  <span className="ladder-mark" aria-hidden="true">
                    {m.reached_at ? "✓" : "·"}
                  </span>
                  <span className="ladder-name">{valueText(s, m.milestone.value_si)}</span>
                  <span className="muted small">{m.reached_at ? `Alcanzado ${instantText(m.reached_at)}` : "Pendiente"}</span>
                </li>
              ))}
            </ol>
          )}
          {unit && (
            <HistoryChart
              title={g.title}
              points={detail.series}
              unit={unit}
              step={s.display_step_si ?? undefined}
              target={s.target_si}
            />
          )}
        </section>
      )}

      {g.kind !== "skill" && (
        <section className="ladder-section" aria-label="Fases">
          <h2>Fases</h2>
          <PhaseList detail={detail} today={today} open={open} run={run} byId={props.byId} zone={props.visual?.zone} onWorkoutStarted={props.onWorkoutStarted} />
        </section>
      )}

      <details className="fold">
        <summary>Datos del objetivo</summary>
        <ul className="pills" aria-label="Ficha">
          <li>{KIND_LABELS[g.kind]}</li>
          <li>{CATEGORY_LABELS[g.category]}</li>
          <li>Prioridad {PRIORITY_LABELS[g.priority].toLowerCase()}</li>
          {s.due_date && <li>Fecha objetivo {formatDay(s.due_date)}</li>}
          {s.target_name && <li>{s.target_name}</li>}
        </ul>
        <dl className="metric-facts goal-facts">
          <div>
            <dt>Valor inicial</dt>
            <dd>{g.kind === "skill" ? `${s.start_si ?? 0} ${(s.start_si ?? 0) === 1 ? "etapa lograda" : "etapas logradas"}` : valueText(s, s.start_si)}</dd>
          </div>
          <div>
            <dt>Resultado actual</dt>
            <dd>{g.kind === "skill" ? (level ?? "—") : valueText(s, s.current_si)}</dd>
          </div>
          <div>
            <dt>Meta</dt>
            <dd>{g.kind === "skill" ? (detail.stages.at(-1)?.name ?? "—") : valueText(s, s.target_si)}</dd>
          </div>
          <div>
            <dt>Progreso</dt>
            <dd>
              <ProgressBar pct={s.progress_pct} label={`Progreso de ${g.title}`} />{" "}
              <span className="muted small">
                {TARGET_STATE_LABELS[s.state]}
                {g.kind === "skill" ? " · etapas logradas sobre el total, no mide la dificultad" : ""}
              </span>
            </dd>
          </div>
          <div>
            <dt>Próximo hito</dt>
            <dd>{next ?? "—"}</dd>
          </div>
          {s.remaining.total_phases > 0 && (
            <div>
              <dt>Cuánto falta</dt>
              <dd>
                {remainingText(s.remaining)}
                {s.remaining.left_si !== null && g.kind !== "skill" && (
                  <span className="small"> · {s.remaining.left_si === 0 ? "Meta alcanzada" : `Faltan ${valueText(s, s.remaining.left_si)}`}</span>
                )}
              </dd>
            </div>
          )}
          {estimateText(s.remaining) && (
            <div>
              <dt>Estimación</dt>
              <dd>
                {estimateText(s.remaining)}
                {s.remaining.estimate.status === "estimated" && <span className="muted small"> · {ESTIMATE_NOTE}</span>}
                {s.remaining.estimate.after_due && (
                  <span className="small" role="note">
                    {" "}
                    {AFTER_DUE_NOTE}
                  </span>
                )}
              </dd>
            </div>
          )}
          {!detail.measurement && (
            <div>
              <dt>Intentos</dt>
              <dd>{s.attempts}</dd>
            </div>
          )}
        </dl>
      </details>

      {!detail.measurement && (
        <section aria-label="Intentos">
          <div className="panel-head">
            <h2>Intentos</h2>
            {open && (
              <button
                type="button"
                className={g.kind === "free" ? "btn btn-primary" : "btn"}
                onClick={() => {
                  setAttemptStage(null);
                  setPanel(panel === "attempt" ? "none" : "attempt");
                }}
              >
                Registrar intento
              </button>
            )}
          </div>
          {detail.attempts.length === 0 ? (
            <p className="muted small">Todavía no hay intentos.</p>
          ) : (
            <ul className="attempt-list">
              {detail.attempts.map((a) => (
                <AttemptItem key={a.id} a={a} detail={detail} open={open} run={run} today={today} onMediaError={setError} />
              ))}
            </ul>
          )}
          {open && <p className="muted small">{METADATA_NOTE}</p>}
        </section>
      )}

      <section aria-label="Historial">
        <Fold summary="Historial">
          <ol className="history-list">
            {history.map((h) => (
              <li key={h.key}>
                <time dateTime={h.at} className="muted small">
                  {instantText(h.at)}
                </time>{" "}
                {h.text}
              </li>
            ))}
          </ol>
        </Fold>
      </section>
    </article>
  );
}
