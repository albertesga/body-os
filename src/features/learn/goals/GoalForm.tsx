// A goal of the user: what it counts, how much and, if they want, until when.
import { useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { GoalInput } from "../../../ipc/bindings/learn/GoalInput";
import type { Goals } from "../../../ipc/bindings/learn/Goals";
import { api } from "../../../ipc/api";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { chosenDomains } from "../DomainTabs";
import { COUNTED, countedOf, countsCards, measureOf, type Counted } from "./goals";

const plans = () => tools.getPracticePlans();

export function GoalForm(props: { state: LearnState; id: number | null; start: GoalInput; onSaved: (g: Goals) => void; onCancel: () => void }) {
  const { start } = props;
  const [g, setG] = useState(start);
  const [target, setTarget] = useState(String(start.targetValue));
  const types = useLoad(api.listCardTypes);
  const skills = useLoad(plans);
  const { busy, error, act } = useAct();
  const set = (patch: Partial<GoalInput>) => setG((x) => ({ ...x, ...patch }));
  const counted = countedOf(g);
  const domains = chosenDomains(props.state);
  const mine = (skills.data?.skills ?? []).filter((s) => s.domains.includes(g.domainId));
  const count = (c: Counted) => {
    const unit = countsCards(c) ? "tarjetas" : "veces";
    // The unit follows what is counted until the user writes their own.
    set({ ...measureOf(c, g, g.measure.cardTypeKey), ...(["tarjetas", "veces"].includes(g.unit) && { unit }) });
  };
  const inTopic = g.measure.topicId !== null;
  return (
    <form
      className="mini-form"
      aria-label={props.id ? "Cambiar la meta" : "Meta nueva"}
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(() => tools.saveGoal(props.id, { ...g, targetValue: Number(target) || 0, milestones: g.milestones.filter((m) => m.title.trim()) }), props.onSaved);
      }}
    >
      <label>
        Qué quieres conseguir
        <input autoFocus value={g.title} placeholder="Recordar 50 expresiones" onChange={(e) => set({ title: e.target.value })} />
      </label>
      <div className="pair">
        <label>
          De qué
          <select
            value={g.domainId}
            disabled={inTopic}
            onChange={(e) => set({ domainId: e.target.value, skillKeys: [], measure: { ...g.measure, cardTypeKey: null, methodKey: null } })}
          >
            {domains.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          Qué cuenta
          <select value={counted} onChange={(e) => count(e.target.value as Counted)}>
            {COUNTED.map((c) => (
              <option key={c.id} value={c.id}>
                {c.label}
              </option>
            ))}
          </select>
        </label>
      </div>
      {countsCards(counted) && (
        <label>
          De qué tipo
          <select value={g.measure.cardTypeKey ?? ""} onChange={(e) => set({ measure: { ...g.measure, cardTypeKey: e.target.value || null } })}>
            <option value="">De cualquiera</option>
            {(types.data ?? [])
              .filter((t) => t.domainId === null || t.domainId === g.domainId)
              .map((t) => (
                <option key={t.id} value={t.key}>
                  {t.label}
                </option>
              ))}
          </select>
        </label>
      )}
      {countsCards(counted) && inTopic && <p className="muted">Solo cuentan las tarjetas de ese tema.</p>}
      {counted === "practise" && !g.measure.methodKey && (
        <label>
          Qué práctica
          <select value={g.skillKeys[0] ?? ""} onChange={(e) => set({ skillKeys: e.target.value ? [e.target.value] : [] })}>
            <option value="">Elige una</option>
            {mine.map((s) => (
              <option key={s.key} value={s.key}>
                {s.label}
              </option>
            ))}
          </select>
        </label>
      )}
      <div className="pair">
        <label>
          Cuántas
          <input inputMode="numeric" value={target} onChange={(e) => setTarget(e.target.value)} />
        </label>
        <label>
          De qué se cuentan
          <input value={g.unit} placeholder="expresiones" onChange={(e) => set({ unit: e.target.value })} />
        </label>
        <label>
          Para cuándo (si quieres)
          <input type="date" value={g.deadlineOn ?? ""} onChange={(e) => set({ deadlineOn: e.target.value || null })} />
        </label>
      </div>
      <Fold summary="Pasos intermedios">
        <Steps steps={g.milestones} onChange={(milestones) => set({ milestones })} />
      </Fold>
      <Problem text={error ?? types.error ?? skills.error} />
      <div className="row">
        <button type="submit" className="btn btn-primary" disabled={busy}>
          Guardar la meta
        </button>
        <button type="button" className="btn-text" onClick={props.onCancel}>
          Cancelar
        </button>
      </div>
    </form>
  );
}

function Steps({ steps, onChange }: { steps: GoalInput["milestones"]; onChange: (s: GoalInput["milestones"]) => void }) {
  const edit = (i: number, patch: Partial<GoalInput["milestones"][number]>) => onChange(steps.map((s, k) => (k === i ? { ...s, ...patch } : s)));
  return (
    <div className="mini-form">
      <p className="muted">Con una cantidad se marcan solos al llegar. Sin ella, los marcas tú.</p>
      {steps.map((s, i) => (
        <div key={i} className="field-row">
          <input aria-label={`Paso ${i + 1}`} value={s.title} placeholder="Las 20 primeras" onChange={(e) => edit(i, { title: e.target.value })} />
          <input
            aria-label={`Cantidad del paso ${i + 1}`}
            inputMode="numeric"
            placeholder="20"
            value={s.targetValue ?? ""}
            onChange={(e) => edit(i, { targetValue: Number(e.target.value.replace(/\D/g, "")) || null })}
          />
          <button type="button" className="btn-text" aria-label={`Quitar el paso ${i + 1}`} onClick={() => onChange(steps.filter((_, k) => k !== i))}>
            Quitar
          </button>
        </div>
      ))}
      <button type="button" className="btn" onClick={() => onChange([...steps, { id: null, title: "", targetValue: null }])}>
        Añadir un paso
      </button>
    </div>
  );
}
