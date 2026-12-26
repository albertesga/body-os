// Skills that come back several times a week: which ones, how often and what is due.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { DifficultySuggestion } from "../../../ipc/bindings/learn/DifficultySuggestion";
import type { PlanStatus } from "../../../ipc/bindings/learn/PlanStatus";
import type { PracticePlans } from "../../../ipc/bindings/learn/PracticePlans";
import type { PracticeSkill } from "../../../ipc/bindings/learn/PracticeSkill";
import type { SkillPlan } from "../../../ipc/bindings/learn/SkillPlan";
import type { SkillPlanInput } from "../../../ipc/bindings/learn/SkillPlanInput";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";
import { countOf, domainLook, whenLabel } from "../labels";
import { DueSkills } from "./DueSkills";
import type { MethodTarget } from "./MethodLayer";

const plans = () => tools.getPracticePlans();
/** A narrative that is repeated has an end. */
const REPEATED = "repeated_narratives";
const DIFFICULTY = [1, 2, 3, 4, 5].map((id) => ({ id, label: String(id) }));
const TIMES = [1, 2, 3, 4, 5, 6, 7].map((id) => ({ id, label: String(id) }));

export type PlanSeed = { domainId: string; methodKey: string };

export function PlansLayer(props: { state: LearnState; seed?: PlanSeed; onClose: () => void; onPractise: (t: MethodTarget) => void }) {
  const load = useLoad(plans);
  const [editing, setEditing] = useState<SkillPlan | "new" | null>(props.seed ? "new" : null);
  const p = load.data;
  const done = () => {
    setEditing(null);
    load.reload();
  };
  return (
    <Layer label="Prácticas que se repiten" onClose={props.onClose}>
      <div className="wide-sheet narrow">
        <h1>Prácticas que se repiten</h1>
        <Problem text={load.error} />
        {p && editing ? (
          <PlanForm key={editing === "new" ? 0 : editing.id} state={props.state} data={p} plan={editing === "new" ? null : editing} seed={props.seed} onSaved={done} onCancel={() => setEditing(null)} />
        ) : (
          p && <Plans data={p} onEdit={setEditing} onChanged={load.reload} onPractise={props.onPractise} />
        )}
      </div>
    </Layer>
  );
}

function Plans({ data: p, onEdit, onChanged, onPractise }: { data: PracticePlans; onEdit: (p: SkillPlan | "new") => void; onChanged: () => void; onPractise: (t: MethodTarget) => void }) {
  const { busy, error, act } = useAct();
  const status = (id: number, s: PlanStatus) => void act(() => tools.setPracticePlanStatus(id, s), onChanged);
  const plans = p.plans.filter((x) => x.status !== "completed");
  const over = p.plans.filter((x) => x.status === "completed");
  return (
    <>
      <p className="lead">Hablar, argumentar o contar historias se aprende volviendo a hacerlo. Si te sale, tarda más en volver; si no, vuelve antes. Lo que no hagas no se acumula.</p>
      <Problem text={error} />
      {p.queue.today.length > 0 && (
        <section>
          <h2>Toca hoy</h2>
          <DueSkills data={p} onPractise={onPractise} />
        </section>
      )}
      {p.queue.suggestions.map((s) => (
        <Suggestion key={s.planId} suggestion={s} plan={p.plans.find((x) => x.id === s.planId)} onChanged={onChanged} />
      ))}
      <section>
        <h2>Tus prácticas</h2>
        {plans.length === 0 && <p className="muted">Todavía no hay ninguna.</p>}
        <ul className="rows">
          {plans.map((x) => (
            <li key={x.id} className="row-line">
              <span>
                <b>{x.skillLabel}</b> {countOf(x.frequencyPerWeek, "vez", "veces")} por semana. {planText(x)}
              </span>
              <div className="row">
                <button type="button" className="btn" disabled={busy} aria-label={`Cambiar ${x.skillLabel}`} onClick={() => onEdit(x)}>
                  Cambiar
                </button>
                <button type="button" className="btn-text" disabled={busy} aria-label={`${x.status === "active" ? "Parar" : "Seguir con"} ${x.skillLabel}`} onClick={() => status(x.id, x.status === "active" ? "paused" : "active")}>
                  {x.status === "active" ? "Parar" : "Seguir"}
                </button>
              </div>
            </li>
          ))}
          {over.map((x) => (
            <li key={x.id} className="row-line">
              <span>
                <b>{x.skillLabel}</b> Terminada, {countOf(x.repetitionsDone, "vez", "veces")}
              </span>
              <button type="button" className="btn-text" disabled={busy} aria-label={`Volver a ${x.skillLabel}`} onClick={() => status(x.id, "active")}>
                Volver a ella
              </button>
            </li>
          ))}
        </ul>
        <button type="button" className="btn btn-primary" onClick={() => onEdit("new")}>
          Añadir una práctica
        </button>
      </section>
    </>
  );
}

function planText(x: SkillPlan): string {
  if (x.status !== "active") return "Parada.";
  const made = x.targetRepetitions ? `Llevas ${x.repetitionsDone} de ${x.targetRepetitions}. ` : "";
  return `${made}${x.nextDueAt ? `Vuelve ${whenLabel(x.nextDueAt)}.` : ""}`;
}

function Suggestion({ suggestion: s, plan, onChanged }: { suggestion: DifficultySuggestion; plan?: SkillPlan; onChanged: () => void }) {
  const { busy, error, act } = useAct();
  if (!plan) return null;
  const input: SkillPlanInput = { skillKey: plan.skillKey, domainId: plan.domainId, goal: plan.goal, frequencyPerWeek: plan.frequencyPerWeek, difficulty: s.to, assessmentKey: plan.assessmentKey, targetRepetitions: plan.targetRepetitions };
  return (
    <div className="fb">
      <b>{plan.skillLabel}</b>
      <p>{s.message}</p>
      <Problem text={error} />
      <button type="button" className="btn" disabled={busy} onClick={() => void act(() => tools.savePracticePlan(plan.id, input), onChanged)}>
        {s.direction === "up" ? "Subir" : "Bajar"} la dificultad a {s.to}
      </button>
    </div>
  );
}

/** The skill of a method, or the first one that can be practised. */
const skillFor = (skills: PracticeSkill[], domains: string[], seed?: PlanSeed) =>
  (seed && skills.find((s) => s.domains.includes(seed.domainId) && s.methodKeys.includes(seed.methodKey))) ?? skills.find((s) => s.domains.some((d) => domains.includes(d)));

function PlanForm(props: { state: LearnState; data: PracticePlans; plan: SkillPlan | null; seed?: PlanSeed; onSaved: () => void; onCancel: () => void }) {
  const { plan, data } = props;
  const mine = chosenDomains(props.state);
  const skills = data.skills.filter((s) => s.domains.some((d) => mine.some((m) => m.id === d)));
  const first = skillFor(skills, mine.map((m) => m.id), props.seed);
  const [skillKey, setSkillKey] = useState(plan?.skillKey ?? first?.key ?? "");
  const skill = data.skills.find((s) => s.key === skillKey);
  const options = mine.filter((d) => skill?.domains.includes(d.id));
  const [domain, setDomain] = useState(plan?.domainId ?? props.seed?.domainId ?? "");
  const domainId = plan?.domainId ?? (options.some((d) => d.id === domain) ? domain : (options[0]?.id ?? ""));
  const [times, setTimes] = useState(plan?.frequencyPerWeek ?? 2);
  const [difficulty, setDifficulty] = useState(plan?.difficulty ?? 2);
  const [goal, setGoal] = useState(plan?.goal ?? "");
  const [repetitions, setRepetitions] = useState(String(plan?.targetRepetitions ?? 5));
  const { busy, error, act } = useAct();
  const save = () =>
    act(async () => {
      let assessmentKey = plan?.assessmentKey;
      if (!assessmentKey) {
        // The criteria are those of the first method of the skill in that theme.
        const reg = await tools.getMethods(domainId);
        assessmentKey = [...reg.methods, ...reg.coreMethods].find((m) => skill?.methodKeys.includes(m.key))?.assessmentKey ?? "";
      }
      return tools.savePracticePlan(plan?.id ?? null, { skillKey, domainId, goal, frequencyPerWeek: times, difficulty, assessmentKey, targetRepetitions: skillKey === REPEATED ? Number(repetitions) : null });
    }, props.onSaved);
  const noSkill = props.seed && !plan && !skills.some((s) => s.domains.includes(props.seed!.domainId) && s.methodKeys.includes(props.seed!.methodKey));
  return (
    <form
      className="mini-form"
      data-domain={domainLook(domainId)}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {noSkill && <p className="fb">Ese método ya vuelve con los repasos de cada día. Lo que se programa aquí es hablar, argumentar, contar historias, analizar fuentes o hacer humor.</p>}
      {plan ? (
        <h2>{plan.skillLabel}</h2>
      ) : (
        <fieldset className="q">
          <legend>Qué quieres practicar</legend>
          <Picks label="Qué quieres practicar" value={skillKey} onChange={setSkillKey} options={skills.map((s) => ({ id: s.key, label: s.label }))} />
          {skill && <p>{skill.description}</p>}
        </fieldset>
      )}
      {!plan && options.length > 1 && (
        <fieldset className="q">
          <legend>En qué tema</legend>
          <Picks label="En qué tema" value={domainId} onChange={setDomain} options={options.map((d) => ({ id: d.id, label: d.name }))} />
        </fieldset>
      )}
      <fieldset className="q">
        <legend>Cuántas veces por semana</legend>
        <Picks label="Cuántas veces por semana" value={times} onChange={setTimes} options={TIMES} />
      </fieldset>
      <fieldset className="q">
        <legend>Dificultad, de 1 a 5</legend>
        <Picks label="Dificultad, de 1 a 5" value={difficulty} onChange={setDifficulty} options={DIFFICULTY} />
      </fieldset>
      {skillKey === REPEATED && (
        <label>
          Cuántas veces en total
          <input type="number" min={2} max={20} value={repetitions} onChange={(e) => setRepetitions(e.target.value)} />
        </label>
      )}
      <label>
        Para qué (si quieres)
        <input value={goal} placeholder="Contar mi trabajo sin leer" onChange={(e) => setGoal(e.target.value)} />
      </label>
      <Problem text={error} />
      <div className="row">
        <button type="submit" className="btn btn-primary btn-big" disabled={busy || !domainId}>
          Guardar
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}
