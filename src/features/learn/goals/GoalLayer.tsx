// One goal: how far it is, where the number comes from and what can be done with it. A date
// gone by asks for another one and takes nothing away.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { Goal } from "../../../ipc/bindings/learn/Goal";
import type { Goals } from "../../../ipc/bindings/learn/Goals";
import type { GoalStatus } from "../../../ipc/bindings/learn/GoalStatus";
import { tools } from "../../../ipc/learnTools";
import { todayIso } from "../../../shared/dates";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Bar } from "../Bar";
import { Problem, useAct } from "../../../shared/bits";
import { domainLook, longDate } from "../labels";
import { GoalForm } from "./GoalForm";
import { dateText, inputOf, isOpen, isReached } from "./goals";

export function GoalLayer({ id, state, onClose }: { id: number; state: LearnState; onClose: () => void }) {
  const load = useLoad(useCallback(() => tools.getGoals(), []));
  const [saved, setSaved] = useState<Goals>();
  const [editing, setEditing] = useState(false);
  const g = (saved ?? load.data)?.goals.find((x) => x.id === id);
  return (
    <Layer label={g?.title ?? "Meta"} onClose={onClose}>
      <div className="wide-sheet narrow" data-domain={domainLook(g?.domainId ?? null)}>
        <Problem text={load.error} />
        {g && editing && (
          <>
            <h1>Cambiar la meta</h1>
            <GoalForm
              state={state}
              id={g.id}
              start={inputOf(g)}
              onSaved={(next) => {
                setSaved(next);
                setEditing(false);
              }}
              onCancel={() => setEditing(false)}
            />
          </>
        )}
        {g && !editing && <Sheet goal={g} onChanged={setSaved} onEdit={() => setEditing(true)} onClose={onClose} />}
      </div>
    </Layer>
  );
}

function Sheet({ goal: g, onChanged, onEdit, onClose }: { goal: Goal; onChanged: (g: Goals) => void; onEdit: () => void; onClose: () => void }) {
  const { busy, error, act } = useAct();
  const status = (s: GoalStatus, done = onChanged) => void act(() => tools.setGoalStatus(g.id, s), done);
  const open = isOpen(g);
  const noted = g.checks.filter((c) => c.voidsId === null && !c.voided);
  return (
    <>
      <h1>{g.title}</h1>
      <div className="goal-now">
        <p className="lead">
          <b>{g.progress.current}</b> de {g.progress.target} {g.unit}
        </p>
        <Bar value={g.progress.current} of={g.progress.target} />
      </div>
      <p>{g.progress.explanation}</p>
      {open && g.status !== "paused" && dateText(g) && <p>{dateText(g)}</p>}
      {!open && <p>{g.status === "achieved" ? "Conseguida." : "La dejaste."}</p>}
      <Problem text={error} />
      {g.status === "active" && isReached(g) && (
        <div className="fb">
          <b>Has llegado</b>
          <button type="button" className="btn btn-primary" disabled={busy} onClick={() => status("achieved")}>
            Darla por conseguida
          </button>
        </div>
      )}
      {g.milestones.length > 0 && (
        <section>
          <h2>Pasos</h2>
          {g.milestones.map((m) => (
            <label key={m.id} className="wk-check">
              <input
                type="checkbox"
                checked={m.reached}
                disabled={busy || !open || (m.reached && !m.doneAt)}
                onChange={(e) => {
                  const done = e.target.checked;
                  void act(() => tools.setGoalStepDone(m.id, done), onChanged);
                }}
              />
              {m.title}
              {m.targetValue !== null && ` (${m.targetValue})`}
            </label>
          ))}
        </section>
      )}
      {g.measureKind === "manual_checks" && open && <Noting goal={g} onChanged={onChanged} />}
      {noted.length > 0 && (
        <ul className="rows" aria-label="Lo que has apuntado">
          {noted.map((c) => (
            <li key={c.id} className="row-line">
              <span>
                <b>{c.note || "Hecho"}</b> {longDate(c.occurredOn)}
              </span>
              <button type="button" className="btn-text" disabled={busy} aria-label={`Quitar «${c.note || "Hecho"}»`} onClick={() => void act(() => tools.voidGoalCheck(c.id), onChanged)}>
                Quitar
              </button>
            </li>
          ))}
        </ul>
      )}
      <div className="row">
        {open ? (
          <>
            <button type="button" className="btn" onClick={onEdit}>
              {g.deadline.state === "passed" ? "Poner otra fecha" : "Cambiar"}
            </button>
            <button type="button" className="btn" disabled={busy} onClick={() => status(g.status === "paused" ? "active" : "paused")}>
              {g.status === "paused" ? "Seguir con ella" : "Pausar"}
            </button>
            <button type="button" className="btn-text" disabled={busy} onClick={() => status("dropped", onClose)}>
              Dejarla
            </button>
          </>
        ) : (
          <button type="button" className="btn" disabled={busy} onClick={() => status("active")}>
            Retomarla
          </button>
        )}
      </div>
    </>
  );
}

function Noting({ goal, onChanged }: { goal: Goal; onChanged: (g: Goals) => void }) {
  const [note, setNote] = useState("");
  const { busy, error, act } = useAct();
  return (
    <form
      className="mini-form"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(
          () => tools.addGoalCheck({ goalId: goal.id, occurredOn: todayIso(), note }),
          (g) => {
            setNote("");
            onChanged(g);
          },
        );
      }}
    >
      <label>
        Qué has hecho
        <input value={note} placeholder="Expliqué la caída de Roma en 5 minutos" onChange={(e) => setNote(e.target.value)} />
      </label>
      <Problem text={error} />
      <button type="submit" className="btn btn-primary" disabled={busy || !note.trim()}>
        Apuntarlo
      </button>
    </form>
  );
}
