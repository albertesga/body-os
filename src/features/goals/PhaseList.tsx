import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Dose } from "../../ipc/bindings/Dose";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { GoalPhaseView } from "../../ipc/bindings/GoalPhaseView";
import type { PhaseRef } from "../../ipc/bindings/PhaseRef";
import type { PlanItemInput } from "../../ipc/bindings/PlanItemInput";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { zoneOf, type Zone } from "../../shared/zones";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { ExerciseLayer } from "../exercises/ExerciseLayer";
import { PAIN_ADVICE } from "../workout/labels";
import { ProgressBar } from "./GoalDetailView";
import { doseText, phaseLeftText, phaseName } from "./labels";

type Busy = (f: () => Promise<GoalDetail | void>) => Promise<void>;

const keyOf = (k: PhaseRef) => (k.type === "stage" ? `s${k.stage_id}` : k.type === "milestone" ? `m${k.milestone_id}` : "final");

const STATE_LABELS = { reached: "Lograda", current: "Actual", pending: "Pendiente" } as const;

// ---- Editor ----

type DoseForm = {
  setsMin: string;
  setsMax: string;
  kind: "reps" | "seconds";
  min: string;
  max: string;
  perSide: boolean;
  rest: string;
  daysMin: string;
  daysMax: string;
};

type ItemForm = { key: string; role: "practice" | "support"; exerciseId: string | null; name: string; dose: DoseForm; rir: string; cues: string };

let seq = 0;
const newKey = () => `i${++seq}`;

function toForm(d: Dose): DoseForm {
  const r = d.reps ?? d.seconds ?? { min: 10, max: 10 };
  return {
    setsMin: String(d.sets.min),
    setsMax: String(d.sets.max),
    kind: d.reps ? "reps" : "seconds",
    min: String(r.min),
    max: String(r.max),
    perSide: d.per_side,
    rest: String(d.rest_s),
    daysMin: String(d.days_per_week.min),
    daysMax: String(d.days_per_week.max),
  };
}

const DEFAULT_DOSE: Dose = { sets: { min: 3, max: 3 }, reps: { min: 8, max: 12 }, seconds: null, per_side: false, rest_s: 90, days_per_week: { min: 2, max: 3 } };

/** Text → whole number; Rust validates the ranges again. */
const int = (s: string) => {
  const n = Number(s.trim());
  return Number.isInteger(n) ? n : NaN;
};

function fromForm(f: ItemForm): PlanItemInput | string {
  const d = f.dose;
  const nums = [d.setsMin, d.setsMax, d.min, d.max, d.rest, d.daysMin, d.daysMax].map(int);
  if (nums.some((n) => Number.isNaN(n))) return "Escribe números enteros en la pauta.";
  const [setsMin, setsMax, min, max, rest, daysMin, daysMax] = nums as [number, number, number, number, number, number, number];
  const rir = f.rir.trim() === "" ? null : int(f.rir);
  if (rir !== null && Number.isNaN(rir)) return "El RIR debe ser un número entero.";
  const work = { min, max };
  return {
    role: f.role,
    exercise_id: f.role === "support" ? f.exerciseId : null,
    name: f.role === "practice" && f.name.trim() ? f.name.trim() : null,
    dose: {
      sets: { min: setsMin, max: setsMax },
      reps: d.kind === "reps" ? work : null,
      seconds: d.kind === "seconds" ? work : null,
      per_side: d.perSide,
      rest_s: rest,
      days_per_week: { min: daysMin, max: daysMax },
    },
    rir_target: rir,
    cues: f.cues
      .split("\n")
      .map((c) => c.trim())
      .filter(Boolean),
  };
}

function DoseFields(props: { label: string; value: DoseForm; onChange: (d: DoseForm) => void }) {
  const v = props.value;
  const set = (patch: Partial<DoseForm>) => props.onChange({ ...v, ...patch });
  const num = (label: string, value: string, key: keyof DoseForm) => (
    <label className="small">
      {label}
      <input inputMode="numeric" size={3} aria-label={`${label} (${props.label})`} value={value} onChange={(e) => set({ [key]: e.target.value } as Partial<DoseForm>)} />
    </label>
  );
  return (
    <div className="dose-fields row">
      {num("Series mín.", v.setsMin, "setsMin")}
      {num("Series máx.", v.setsMax, "setsMax")}
      <label className="small">
        Medida
        <select aria-label={`Medida (${props.label})`} value={v.kind} onChange={(e) => set({ kind: e.target.value as "reps" | "seconds" })}>
          <option value="reps">Repeticiones</option>
          <option value="seconds">Segundos</option>
        </select>
      </label>
      {num("Mín.", v.min, "min")}
      {num("Máx.", v.max, "max")}
      <label className="small">
        <input type="checkbox" checked={v.perSide} onChange={(e) => set({ perSide: e.target.checked })} /> Por lado
      </label>
      {num("Descanso (s)", v.rest, "rest")}
      {num("Días/semana mín.", v.daysMin, "daysMin")}
      {num("Días/semana máx.", v.daysMax, "daysMax")}
    </div>
  );
}

function PlanEditor(props: { view: GoalPhaseView; goalId: number; today: string; run: Busy; onDone: () => void }) {
  const { view } = props;
  const [items, setItems] = useState<ItemForm[]>(() => [
    ...(view.practice
      ? [
          {
            key: newKey(),
            role: "practice" as const,
            exerciseId: null,
            name: view.practice.item.name ?? "",
            dose: toForm(view.practice.item.dose),
            rir: "",
            cues: view.practice.item.cues.join("\n"),
          },
        ]
      : []),
    ...view.support.map((s) => ({
      key: newKey(),
      role: "support" as const,
      exerciseId: s.item.exercise_id,
      name: s.exercise_name,
      dose: toForm(s.item.dose),
      rir: s.item.rir_target === null ? "" : String(s.item.rir_target),
      cues: s.item.cues.join("\n"),
    })),
  ]);
  const [library, setLibrary] = useState<Exercise[]>([]);
  const [pick, setPick] = useState("");
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.getExerciseLibrary().then(
      (l) => setLibrary(l.exercises.filter((e) => !e.deprecated && !e.archived)),
      () => setLibrary([]),
    );
  }, []);
  const update = (key: string, patch: Partial<ItemForm>) => setItems(items.map((i) => (i.key === key ? { ...i, ...patch } : i)));
  const hasPractice = items.some((i) => i.role === "practice");
  const supports = items.filter((i) => i.role === "support").length;

  async function save() {
    const out: PlanItemInput[] = [];
    for (const f of items) {
      const r = fromForm(f);
      if (typeof r === "string") return setError(r);
      out.push(r);
    }
    setError(undefined);
    await props.run(async () => {
      const d = await api.setGoalPhasePlan(props.goalId, view.phase.key, out, props.today);
      props.onDone();
      return d;
    });
  }

  return (
    <div className="plan-editor" aria-label="Editar plan de la fase">
      {items.map((f) => (
        <fieldset key={f.key} className="plan-editor-item">
          <legend>{f.role === "practice" ? "Práctica principal" : f.name}</legend>
          {f.role === "practice" && (
            <label className="small">
              Nombre (opcional)
              <input value={f.name} maxLength={120} placeholder={view.phase.name} onChange={(e) => update(f.key, { name: e.target.value })} />
            </label>
          )}
          <DoseFields label={f.role === "practice" ? "práctica" : f.name} value={f.dose} onChange={(dose) => update(f.key, { dose })} />
          {f.role === "support" && (
            <label className="small">
              RIR objetivo
              <input inputMode="numeric" size={3} value={f.rir} onChange={(e) => update(f.key, { rir: e.target.value })} />
            </label>
          )}
          <label className="small">
            Claves de ejecución (una por línea, hasta 4)
            <textarea rows={3} value={f.cues} onChange={(e) => update(f.key, { cues: e.target.value })} />
          </label>
          <button type="button" className="btn btn-ghost small" onClick={() => setItems(items.filter((i) => i.key !== f.key))}>
            Quitar
          </button>
        </fieldset>
      ))}
      <div className="row">
        {!hasPractice && (
          <button
            type="button"
            className="btn btn-ghost small"
            onClick={() =>
              setItems([{ key: newKey(), role: "practice", exerciseId: null, name: "", dose: toForm({ ...DEFAULT_DOSE, reps: null, seconds: { min: 10, max: 20 } }), rir: "", cues: "" }, ...items])
            }
          >
            Añadir práctica
          </button>
        )}
        {supports < 3 && (
          <>
            <select aria-label="Ejercicio de apoyo" value={pick} onChange={(e) => setPick(e.target.value)}>
              <option value="">Elige un ejercicio…</option>
              {library
                .filter((e) => !items.some((i) => i.exerciseId === e.id))
                .map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.name.es}
                  </option>
                ))}
            </select>
            <button
              type="button"
              className="btn btn-ghost small"
              disabled={!pick}
              onClick={() => {
                const ex = library.find((e) => e.id === pick);
                if (!ex) return;
                setItems([...items, { key: newKey(), role: "support", exerciseId: ex.id, name: ex.name.es, dose: toForm(DEFAULT_DOSE), rir: "2", cues: "" }]);
                setPick("");
              }}
            >
              Añadir apoyo
            </button>
          </>
        )}
      </div>
      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="row">
        <button type="button" className="btn btn-primary small" onClick={() => void save()}>
          Guardar plan
        </button>
        <button type="button" className="btn btn-ghost small" onClick={props.onDone}>
          Cancelar
        </button>
      </div>
    </div>
  );
}

// ---- View ----

function PhaseItem(props: {
  view: GoalPhaseView;
  detail: GoalDetail;
  today: string;
  open: boolean;
  run: Busy;
  onAttempt?: (stageId: number) => void;
  onWorkoutStarted?: (w: WorkoutView) => void;
  byId?: ReadonlyMap<string, Exercise>;
}) {
  const { view, detail } = props;
  const s = detail.summary;
  const p = view.phase;
  const hasPlan = view.practice !== null || view.support.length > 0;
  const [expanded, setExpanded] = useState(p.state === "current");
  const [editing, setEditing] = useState(false);
  const [sheet, setSheet] = useState<string>();
  const [error, setError] = useState<string>();
  const name = phaseName(p, s);
  const stageId = p.key.type === "stage" ? p.key.stage_id : null;

  const canTry = stageId !== null && props.onAttempt !== undefined && p.state !== "reached";
  const canEdit = hasPlan || !detail.measurement;

  async function train() {
    setError(undefined);
    try {
      const w = await api.startWorkout({ type: "goal_phase", goal_id: s.goal.id, phase: p.key }, props.today);
      props.onWorkoutStarted?.(w);
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  return (
    <li className="phase" data-state={p.state}>
      <button type="button" className="phase-head" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
        <span className="ladder-mark" aria-hidden="true">
          {p.state === "reached" ? "✓" : p.position}
        </span>
        <span className="phase-name">
          Fase {p.position}: {name}
        </span>
        <span className="phase-state">{STATE_LABELS[p.state]}</span>
        <span className="phase-left">{phaseLeftText(p, s)}</span>
      </button>
      {expanded && (
        <div className="phase-body">
          {p.state !== "reached" && p.pct !== null && <ProgressBar pct={p.pct} label={`Progreso de la fase ${p.position}`} />}
          {editing ? (
            <PlanEditor view={view} goalId={s.goal.id} today={props.today} run={props.run} onDone={() => setEditing(false)} />
          ) : (
            <>
              {view.practice && (
                <section className="phase-practice" aria-label={`Práctica de la fase ${p.position}`}>
                  <h3>Práctica: {view.practice.name}</h3>
                  <p>{doseText(view.practice.item.dose)}</p>
                  {view.practice.item.cues.length > 0 && (
                    <ul className="cues">
                      {view.practice.item.cues.map((c, i) => (
                        <li key={i}>{c}</li>
                      ))}
                    </ul>
                  )}
                  <p className="source-note small">{view.practice.basis_text}</p>
                </section>
              )}
              {view.support.length > 0 && (
                <section className="phase-support" aria-label={`Ejercicios de apoyo de la fase ${p.position}`}>
                  <h3>Ejercicios de apoyo</h3>
                  <ul>
                    {view.support.map((x) => {
                      const e = x.item.exercise_id === null ? undefined : props.byId?.get(x.item.exercise_id);
                      return (
                        <li key={x.item.id} data-zone={e ? zoneOf(e) : undefined}>
                          {e && <ExerciseArt exercise={e} decorative />}
                          <div>
                            <strong>{e?.name.es ?? x.exercise_name}</strong>
                            {!x.available && <span className="tag">No disponible</span>}
                            <p>{doseText(x.item.dose, x.item.rir_target)}</p>
                            {e && (
                              <button type="button" className="btn-text" aria-label={`Ver la técnica de ${e.name.es} en su ficha`} onClick={() => setSheet(e.id)}>
                                Ver la técnica en su ficha
                              </button>
                            )}
                            <details className="small">
                              <summary>Base de la pauta</summary>
                              <p>{x.basis_text}</p>
                              {x.bases.length > 0 && (
                                <ul>
                                  {x.bases.map((b, i) => (
                                    <li key={i}>
                                      {b.verified ? "Verificada" : "Heurística"}: {b.text}
                                    </li>
                                  ))}
                                </ul>
                              )}
                            </details>
                          </div>
                        </li>
                      );
                    })}
                  </ul>
                </section>
              )}
              {!hasPlan && !detail.measurement && <p className="muted small">Sin plan para esta fase. Añade una práctica o ejercicios de apoyo.</p>}
              {hasPlan && (
                <p className={detail.stop_text ? "banner banner-warn small" : "muted small"} role="note">
                  {detail.stop_text ? `${detail.stop_text} (pauta de la app, sin referencia verificada)` : PAIN_ADVICE}
                </p>
              )}
              {error && (
                <p className="banner banner-error" role="alert">
                  {error}
                </p>
              )}
              {props.open && (
                <>
                  {(view.can_train || canTry) && (
                    <div className="row">
                      {view.can_train && (
                        <button type="button" className={p.state === "reached" ? "btn" : "btn btn-primary btn-xl"} onClick={() => void train()}>
                          Entrenar esta fase
                        </button>
                      )}
                      {canTry && (
                        <button type="button" className={view.can_train ? "btn" : "btn btn-primary btn-xl"} onClick={() => props.onAttempt!(stageId)}>
                          Registrar intento de esta fase
                        </button>
                      )}
                    </div>
                  )}
                  {(canEdit || view.has_catalog_plan || stageId !== null) && (
                    <details className="phase-more">
                      <summary>Más opciones</summary>
                      <div className="row">
                        {canEdit && (
                          <button type="button" className="btn" onClick={() => setEditing(true)}>
                            Editar plan
                          </button>
                        )}
                        {view.has_catalog_plan && (
                          <button type="button" className="btn" onClick={() => void props.run(() => api.resetGoalPhasePlan(s.goal.id, p.key, props.today))}>
                            Volver a la pauta de la app
                          </button>
                        )}
                        {stageId !== null && (
                          <button
                            type="button"
                            className="btn"
                            aria-label={`${p.state === "reached" ? "Desmarcar" : "Marcar como lograda"} ${p.name}`}
                            onClick={() => void props.run(() => api.setStageReached(s.goal.id, stageId, p.state !== "reached", props.today))}
                          >
                            {p.state === "reached" ? "Desmarcar" : "Marcar como lograda"}
                          </button>
                        )}
                      </div>
                    </details>
                  )}
                </>
              )}
            </>
          )}
        </div>
      )}
      {sheet && <ExerciseLayer exerciseId={sheet} onClose={() => setSheet(undefined)} />}
    </li>
  );
}

/** Phases of a goal: reached, current (open) and pending (folded), each with its plan
 * and what is left. Doses and texts of the plan come from Rust. */
export function PhaseList(props: {
  detail: GoalDetail;
  today: string;
  open: boolean;
  run: Busy;
  onAttempt?: (stageId: number) => void;
  onWorkoutStarted?: (w: WorkoutView) => void;
  /** Library, to draw the support exercises. */
  byId?: ReadonlyMap<string, Exercise>;
  /** Colour of the path. */
  zone?: Zone;
}) {
  if (props.detail.phases.length === 0) return <p className="muted small">Fija un target para ver las fases.</p>;
  return (
    <ol className="phases" data-zone={props.zone}>
      {props.detail.phases.map((v) => (
        // Keyed by state too: when a phase becomes current it opens, the previous one folds.
        <PhaseItem key={`${keyOf(v.phase.key)}-${v.phase.state}`} view={v} {...props} />
      ))}
    </ol>
  );
}
