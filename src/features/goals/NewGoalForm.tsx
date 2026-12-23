import { useState, type FormEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Direction } from "../../ipc/bindings/Direction";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalCategory } from "../../ipc/bindings/GoalCategory";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { GoalInput } from "../../ipc/bindings/GoalInput";
import type { GoalPriority } from "../../ipc/bindings/GoalPriority";
import type { PerformanceTemplate } from "../../ipc/bindings/PerformanceTemplate";
import type { Side } from "../../ipc/bindings/Side";
import type { SkillCategory } from "../../ipc/bindings/SkillCategory";
import type { SkillDef } from "../../ipc/bindings/SkillDef";
import { parseNumber } from "../../shared/units";
import { SIDE_LABELS } from "../assessment/labels";
import { CATEGORY_LABELS, FREE_UNITS, LEVEL_LABELS, NO_SOURCE, PRIORITY_LABELS, criterionText, fromUnit, perfUnit, unitLabel } from "./labels";
import { StageEditor, newKey, toStageInputs, type EditableStage } from "./StageEditor";

type Mode = "skill" | "own-skill" | "performance" | "free";

const SKILL_CATS: SkillCategory[] = ["calisthenics", "mobility", "movement"];

/** Comma or semicolon separated numbers ("3; 5; 8" or "3, 5, 8" when no decimals). */
function parseList(text: string): number[] | undefined {
  const parts = text.split(/[;\s]+|,(?=\s)/).map((p) => p.trim()).filter(Boolean);
  const out: number[] = [];
  for (const p of parts) {
    const v = parseNumber(p);
    if (typeof v !== "number") return undefined;
    out.push(v);
  }
  return out;
}

function Common(props: {
  title: string;
  setTitle: (t: string) => void;
  priority: GoalPriority;
  setPriority: (p: GoalPriority) => void;
  due: string;
  setDue: (d: string) => void;
  today: string;
}) {
  return (
    <>
      <label className="field">
        Título
        <input value={props.title} maxLength={120} onChange={(e) => props.setTitle(e.target.value)} />
      </label>
      <div className="row-fields">
        <label className="field">
          Prioridad
          <select value={props.priority} onChange={(e) => props.setPriority(e.target.value as GoalPriority)}>
            {(["high", "medium", "low"] as const).map((p) => (
              <option key={p} value={p}>
                {PRIORITY_LABELS[p]}
              </option>
            ))}
          </select>
        </label>
        <label className="field">
          Fecha objetivo (opcional)
          <input type="date" value={props.due} min={props.today} onChange={(e) => props.setDue(e.target.value)} />
        </label>
      </div>
    </>
  );
}

const editable = (s: SkillDef): EditableStage[] => s.stages.map((st) => ({ id: null, name: st.name.es, criterion: st.criterion, key: newKey() }));

/** Creates a goal: a catalog skill (its stages copied and editable), an own skill, a
 * performance template (shares the dashboard's metric target) or a free goal. */
export function NewGoalForm(props: {
  catalog: GoalCatalog;
  today: string;
  /** Challenge or measurable goal already chosen in the catalogue. */
  initial?: { skill: SkillDef } | { template: PerformanceTemplate };
  onCreated: (d: GoalDetail) => void;
  onCancel: () => void;
}) {
  const given = props.initial;
  const skill0 = given && "skill" in given ? given.skill : undefined;
  const template0 = given && "template" in given ? given.template : undefined;
  const [mode, setMode] = useState<Mode>(template0 ? "performance" : "skill");
  const [skillCat, setSkillCat] = useState<SkillCategory>(skill0?.category ?? "calisthenics");
  const [skill, setSkill] = useState<SkillDef | undefined>(skill0);
  const [stages, setStages] = useState<EditableStage[]>(() => (skill0 ? editable(skill0) : []));
  const [initial, setInitial] = useState(0);
  const [template, setTemplate] = useState<PerformanceTemplate | undefined>(template0);
  const [option, setOption] = useState(0);
  const [side, setSide] = useState<Side>(template0?.id === "grip-strength" ? "right" : "none");
  const [title, setTitle] = useState(skill0?.name.es ?? template0?.name.es ?? "");
  const [category, setCategory] = useState<GoalCategory>("other");
  const [priority, setPriority] = useState<GoalPriority>("medium");
  const [due, setDue] = useState("");
  const [unit, setUnit] = useState<DisplayUnit>("s");
  const [direction, setDirection] = useState<Direction>("higher-better");
  const [start, setStart] = useState("");
  const [target, setTarget] = useState("");
  const [milestones, setMilestones] = useState("");
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);

  function chooseMode(m: Mode) {
    setMode(m);
    setError(undefined);
    setSkill(undefined);
    setTemplate(undefined);
    setTitle("");
    setInitial(0);
    setStages(
      m === "own-skill"
        ? [
            { id: null, name: "", criterion: null, key: newKey() },
            { id: null, name: "", criterion: null, key: newKey() },
          ]
        : [],
    );
    if (m === "own-skill") setCategory("calisthenics");
    if (m === "free") setCategory("other");
  }

  function chooseSkill(s: SkillDef) {
    setSkill(s);
    setTitle(s.name.es);
    setInitial(0);
    setStages(editable(s));
  }

  function chooseTemplate(t: PerformanceTemplate) {
    setTemplate(t);
    setOption(0);
    setTitle(t.name.es);
    setSide(t.id === "grip-strength" ? "right" : "none");
  }

  const perfOption = template?.options[option];
  const perSide = perfOption?.ref_id === "grip-strength";

  async function submit(e: FormEvent) {
    e.preventDefault();
    setError(undefined);
    const ms = parseList(milestones);
    if (ms === undefined) {
      setError("Escribe los hitos como números separados por punto y coma.");
      return;
    }
    const base: GoalInput = {
      kind: "skill",
      title,
      category,
      priority,
      due_date: due || null,
      skill_id: null,
      stages: [],
      initial_reached: 0,
      target_ref: null,
      target_value_si: null,
      free: null,
      milestones: [],
    };
    let input: GoalInput;
    if (mode === "skill") {
      if (!skill) return setError("Elige una habilidad.");
      // Edited stages travel; an untouched list could also be left to Rust.
      input = { ...base, skill_id: skill.id, category: skill.category, stages: toStageInputs(stages), initial_reached: initial };
    } else if (mode === "own-skill") {
      input = { ...base, stages: toStageInputs(stages), initial_reached: initial };
    } else if (mode === "performance") {
      if (!template || !perfOption) return setError("Elige una plantilla.");
      const v = parseNumber(target);
      if (v === undefined) return setError("El objetivo debe ser un número.");
      const pu = perfUnit(perfOption.ref_id);
      const conv = (x: number) => (pu ? fromUnit(x, pu) : x);
      input = {
        ...base,
        kind: "performance",
        category: "performance",
        target_ref: { kind: perfOption.target_kind, ref_id: perfOption.ref_id, side: perSide ? side : "none" },
        target_value_si: v === null ? null : conv(v),
        milestones: ms.map(conv),
      };
    } else {
      const s = parseNumber(start);
      const t = parseNumber(target);
      if (typeof s !== "number" || typeof t !== "number") return setError("Escribe el valor inicial y el objetivo.");
      input = {
        ...base,
        kind: "free",
        free: { unit, direction, start_si: fromUnit(s, unit), target_si: fromUnit(t, unit) },
        milestones: ms.map((m) => fromUnit(m, unit)),
      };
    }
    setBusy(true);
    try {
      props.onCreated(await api.createGoal(input, props.today));
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  const common = <Common title={title} setTitle={setTitle} priority={priority} setPriority={setPriority} due={due} setDue={setDue} today={props.today} />;

  return (
    <form className="goal-form" onSubmit={(e) => void submit(e)} aria-label="Nuevo objetivo">
      <div className="panel-head">
        <h1>Nuevo objetivo</h1>
        <button type="button" className="btn btn-ghost" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
      <div className="segmented" role="radiogroup" aria-label="Tipo de objetivo">
        {(
          [
            ["skill", "Habilidad"],
            ["performance", "Rendimiento"],
            ["free", "Libre"],
            ["own-skill", "Habilidad propia"],
          ] as const
        ).map(([m, label]) => (
          <button key={m} type="button" role="radio" aria-checked={mode === m} onClick={() => chooseMode(m)}>
            {label}
          </button>
        ))}
      </div>

      {mode === "skill" && (
        <>
          <div className="segmented" role="radiogroup" aria-label="Categoría">
            {SKILL_CATS.map((c) => (
              <button key={c} type="button" role="radio" aria-checked={skillCat === c} onClick={() => setSkillCat(c)}>
                {CATEGORY_LABELS[c]}
              </button>
            ))}
          </div>
          <ul className="skill-list" aria-label={`Habilidades de ${CATEGORY_LABELS[skillCat]}`}>
            {props.catalog.skills
              .filter((s) => s.category === skillCat)
              .map((s) => (
                <li key={s.id}>
                  <button type="button" className="chip" aria-pressed={skill?.id === s.id} onClick={() => chooseSkill(s)}>
                    <span>{s.name.es}</span>
                    <span className="chip-hint">
                      Nivel orientativo: {LEVEL_LABELS[s.level].toLowerCase()} · {s.stages.length} etapas{s.demanding ? " · exigente" : ""}
                    </span>
                  </button>
                </li>
              ))}
          </ul>
          {skill && (
            <section className="skill-preview" aria-label={`Progresión de ${skill.name.es}`}>
              <p className="muted small">{skill.description}</p>
              <p className="source-note small">{skill.source ? `Fuente: ${skill.source}` : NO_SOURCE}</p>
              <h3>Etapas (puedes editarlas)</h3>
              <StageEditor stages={stages} onChange={setStages} />
              <InitialSelect stages={stages} initial={initial} setInitial={setInitial} />
              {common}
            </section>
          )}
        </>
      )}

      {mode === "own-skill" && (
        <>
          <label className="field">
            Categoría
            <select value={category} onChange={(e) => setCategory(e.target.value as GoalCategory)}>
              {(["calisthenics", "mobility", "movement", "other"] as const).map((c) => (
                <option key={c} value={c}>
                  {CATEGORY_LABELS[c]}
                </option>
              ))}
            </select>
          </label>
          {common}
          <h3>Etapas</h3>
          <StageEditor stages={stages} onChange={setStages} />
          <InitialSelect stages={stages} initial={initial} setInitial={setInitial} />
        </>
      )}

      {mode === "performance" && (
        <>
          <ul className="skill-list" aria-label="Plantillas de rendimiento">
            {props.catalog.performance_templates.map((t) => (
              <li key={t.id}>
                <button type="button" className="chip" aria-pressed={template?.id === t.id} onClick={() => chooseTemplate(t)}>
                  {t.name.es}
                </button>
              </li>
            ))}
          </ul>
          {template && perfOption && (
            <>
              {template.options.length > 1 && (
                <label className="field">
                  Medida
                  <select value={option} onChange={(e) => setOption(Number(e.target.value))}>
                    {template.options.map((o, i) => (
                      <option key={o.ref_id} value={i}>
                        {o.label}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              {perSide && (
                <label className="field">
                  Lado
                  <select value={side} onChange={(e) => setSide(e.target.value as Side)}>
                    <option value="right">{SIDE_LABELS.right}</option>
                    <option value="left">{SIDE_LABELS.left}</option>
                  </select>
                </label>
              )}
              {common}
              <label className="field">
                Valor objetivo{perfUnit(perfOption.ref_id) ? ` (${unitLabel(perfUnit(perfOption.ref_id)!)})` : ""}
                <input inputMode="decimal" value={target} onChange={(e) => setTarget(e.target.value)} placeholder="Vacío: usar el que ya tengas" />
              </label>
              <label className="field">
                Hitos (opcional, separados por punto y coma)
                <input value={milestones} onChange={(e) => setMilestones(e.target.value)} />
              </label>
              <p className="muted small">
                Es el mismo objetivo que ves en Mi cuerpo. El progreso sale de tus resultados de evaluación{perfOption.target_kind === "exercise-e1rm" ? " o del e1RM de entrenamiento" : ""}.
              </p>
            </>
          )}
        </>
      )}

      {mode === "free" && (
        <>
          {common}
          <div className="row-fields">
            <label className="field">
              Categoría
              <select value={category} onChange={(e) => setCategory(e.target.value as GoalCategory)}>
                {(["calisthenics", "mobility", "movement", "performance", "other"] as const).map((c) => (
                  <option key={c} value={c}>
                    {CATEGORY_LABELS[c]}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              Unidad
              <select value={unit} onChange={(e) => setUnit(e.target.value as DisplayUnit)}>
                {FREE_UNITS.map((u) => (
                  <option key={u} value={u}>
                    {unitLabel(u)}
                  </option>
                ))}
              </select>
            </label>
            <label className="field">
              Sentido
              <select value={direction} onChange={(e) => setDirection(e.target.value as Direction)}>
                <option value="higher-better">Más es mejor</option>
                <option value="lower-better">Menos es mejor</option>
              </select>
            </label>
          </div>
          <div className="row-fields">
            <label className="field">
              Valor inicial
              <input inputMode="decimal" value={start} onChange={(e) => setStart(e.target.value)} />
            </label>
            <label className="field">
              Objetivo
              <input inputMode="decimal" value={target} onChange={(e) => setTarget(e.target.value)} />
            </label>
          </div>
          <label className="field">
            Hitos (opcional, separados por punto y coma)
            <input value={milestones} onChange={(e) => setMilestones(e.target.value)} />
          </label>
        </>
      )}

      {error && (
        <p className="field-error" role="alert">
          {error}
        </p>
      )}
      <div className="form-actions">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Crear objetivo
        </button>
      </div>
    </form>
  );
}

function InitialSelect(props: { stages: EditableStage[]; initial: number; setInitial: (n: number) => void }) {
  return (
    <label className="field">
      Ya domino
      <select value={props.initial} onChange={(e) => props.setInitial(Number(e.target.value))}>
        <option value={0}>Ninguna etapa todavía</option>
        {props.stages.map((s, i) => (
          <option key={s.key} value={i + 1}>
            Hasta la etapa {i + 1}: {s.name || "sin nombre"}
            {s.criterion ? ` (${criterionText(s.criterion)})` : ""}
          </option>
        ))}
      </select>
    </label>
  );
}
