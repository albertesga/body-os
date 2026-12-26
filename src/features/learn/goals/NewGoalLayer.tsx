// Adding a goal: ideas that need one press, one for each topic of the library, or one's own.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { GoalInput } from "../../../ipc/bindings/learn/GoalInput";
import type { Goals } from "../../../ipc/bindings/learn/Goals";
import type { GoalTemplate } from "../../../ipc/bindings/learn/GoalTemplate";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { chosenDomains, DomainTabs } from "../DomainTabs";
import { domainLook } from "../labels";
import { GoalForm } from "./GoalForm";
import { emptyGoal, goalFrom } from "./goals";

const nameOf = (t: GoalTemplate) => /«(.+)»/.exec(t.title)?.[1] ?? t.title;

export function NewGoalLayer({ state, onClose }: { state: LearnState; onClose: () => void }) {
  const load = useLoad(useCallback(() => tools.getGoals(), []));
  const [saved, setSaved] = useState<Goals>();
  const [domain, setDomain] = useState(chosenDomains(state)[0]?.id ?? "");
  const [form, setForm] = useState<GoalInput>();
  /** The goals added from here, to take them back. */
  const [added, setAdded] = useState<Record<string, number>>({});
  const [topic, setTopic] = useState("");
  const { busy, error, act } = useAct();
  const data = saved ?? load.data;
  const own = (data?.templates ?? []).filter((t) => t.domainId === domain);
  const topics = own.filter((t) => t.topicId !== null);
  const chosen = topics.find((t) => t.key === topic);
  const add = (t: GoalTemplate) =>
    act(
      () => tools.saveGoal(null, goalFrom(t)),
      (g) => {
        setSaved(g);
        const id = g.templates.find((x) => x.key === t.key)?.activeGoalId;
        if (id) setAdded((a) => ({ ...a, [t.key]: id }));
      },
    );
  const row = (t: GoalTemplate) => (
    <li key={t.key} className="row-line">
      <span>
        <b>{t.title}</b>
        {t.targetValue === 1 && "Basta con hacerlo una vez"}
      </span>
      {t.activeGoalId === null ? (
        <div className="row">
          <button type="button" className="btn" disabled={busy} aria-label={`Añadir «${t.title}»`} onClick={() => void add(t)}>
            Añadir
          </button>
          <button type="button" className="btn-text" aria-label={`Ajustar «${t.title}»`} onClick={() => setForm(goalFrom(t))}>
            Ajustar
          </button>
        </div>
      ) : (
        <div className="row">
          <span>En marcha</span>
          {added[t.key] !== undefined && (
            <button type="button" className="btn-text" disabled={busy} aria-label={`Deshacer «${t.title}»`} onClick={() => void act(() => tools.setGoalStatus(added[t.key]!, "dropped"), setSaved)}>
              Deshacer
            </button>
          )}
        </div>
      )}
    </li>
  );
  return (
    <Layer label="Añadir una meta" onClose={onClose}>
      <div className="wide-sheet" data-domain={domainLook(domain)}>
        <h1>Añadir una meta</h1>
        {form ? (
          <GoalForm state={state} id={null} start={form} onSaved={onClose} onCancel={() => setForm(undefined)} />
        ) : (
          <>
            <DomainTabs
              state={state}
              value={domain}
              onChange={(d) => {
                setDomain(d);
                setTopic("");
              }}
            />
            <Problem text={error ?? load.error} />
            {data && (
              <>
                <ul className="rows" aria-label="Ideas">
                  {own.filter((t) => t.topicId === null).map(row)}
                </ul>
                {topics.length > 0 && (
                  <section className="mini-form">
                    <label>
                      Recordar un tema entero
                      <select value={topic} onChange={(e) => setTopic(e.target.value)}>
                        <option value="">Elige un tema</option>
                        {topics.map((t) => (
                          <option key={t.key} value={t.key}>
                            {nameOf(t)}
                          </option>
                        ))}
                      </select>
                    </label>
                    {chosen && <ul className="rows">{row(chosen)}</ul>}
                  </section>
                )}
                <button type="button" className="btn" onClick={() => setForm(emptyGoal(domain))}>
                  Crear la mía
                </button>
              </>
            )}
          </>
        )}
      </div>
    </Layer>
  );
}
