// A challenge before starting it: its phases in order and one button. Nothing to fill in;
// marking the phases already mastered is optional.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { SkillDef } from "../../ipc/bindings/SkillDef";
import { ExerciseMotion } from "../../shared/ExerciseMotion";
import { Layer } from "../../shared/Layer";
import { CATEGORY_LABELS, criterionText, LEVEL_LABELS, NO_SOURCE } from "./labels";
import { skillVisual } from "./visual";

export function ChallengePath(props: {
  skill: SkillDef;
  byId: ReadonlyMap<string, Exercise>;
  today: string;
  onCreated: (d: GoalDetail) => void;
  onCustomize: () => void;
  onClose: () => void;
}) {
  const { skill } = props;
  const look = skillVisual(skill, props.byId);
  const [mastered, setMastered] = useState(0);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();

  async function start() {
    setBusy(true);
    setError(undefined);
    try {
      props.onCreated(
        await api.createGoal(
          {
            kind: "skill",
            title: skill.name.es,
            category: skill.category,
            priority: "medium",
            due_date: null,
            skill_id: skill.id,
            // Empty: Rust copies the phases of the catalog.
            stages: [],
            initial_reached: mastered,
            target_ref: null,
            target_value_si: null,
            free: null,
            milestones: [],
          },
          props.today,
        ),
      );
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
    }
  }

  return (
    <Layer label={`Reto: ${skill.name.es}`} onClose={props.onClose}>
      <div className="split" data-zone={look.zone}>
        <div className="stage">
          <ExerciseMotion exercise={look.exercise ?? { name: skill.name }} />
          {look.exercise && look.exercise.name.es !== skill.name.es && (
            <div className="stage-foot">
              <p>En la imagen: {look.exercise.name.es}.</p>
            </div>
          )}
        </div>
        <div className="split-info">
          <h1 className="display">{skill.name.es}</h1>
          <ul className="pills" aria-label="Datos básicos">
            <li>{CATEGORY_LABELS[skill.category]}</li>
            <li>{LEVEL_LABELS[skill.level]}</li>
            {skill.demanding && <li>Exigente</li>}
          </ul>
          <p>{skill.description}</p>
          <button type="button" className="btn-go" disabled={busy} onClick={() => void start()}>
            Empezar este reto
          </button>
          {error && (
            <p className="banner banner-error" role="alert">
              {error}
            </p>
          )}
          <section aria-labelledby="path-title">
            <h2 id="path-title">El camino, fase a fase</h2>
            <p className="muted">Si ya dominas alguna, márcala y empezarás en la siguiente.</p>
            <ol className="path-list">
              {skill.stages.map((st, i) => {
                const done = i < mastered;
                return (
                  <li key={st.name.es} data-done={done || undefined}>
                    <button type="button" className="mark" aria-pressed={done} aria-label={`Ya domino ${st.name.es}`} onClick={() => setMastered(done ? i : i + 1)}>
                      {done ? "✓" : i + 1}
                    </button>
                    <div>
                      <strong>{st.name.es}</strong>
                      {st.criterion && <p className="muted">Meta: {criterionText(st.criterion)}</p>}
                    </div>
                  </li>
                );
              })}
            </ol>
            <p className="muted small">{skill.source ? `Fuente: ${skill.source}` : NO_SOURCE}</p>
          </section>
          <p>
            <button type="button" className="btn-text" onClick={props.onCustomize}>
              Cambiar fases, fecha o prioridad antes de empezar
            </button>
          </p>
        </div>
      </div>
    </Layer>
  );
}
