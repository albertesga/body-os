import { useState } from "react";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import { tools } from "../../../ipc/learnTools";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { countOf } from "../labels";
import { Big } from "../session/Frame";

const SURE = [1, 2, 3, 4, 5].map((id) => ({ id, label: String(id) }));

/** Looking back at the session, which also ends it. Everything in it can be left blank. */
export function FocusClose({ session: s, onFinished, onCancel }: { session: FocusSessionDetail; onFinished: (s: FocusSessionDetail) => void; onCancel?: () => void }) {
  const [difficulties, setDifficulties] = useState(s.difficulties);
  const [reflection, setReflection] = useState(s.reflection);
  const [confidence, setConfidence] = useState(s.confidence);
  const { busy, error, act } = useAct();
  const here = s.running ? s.stages.find((x) => x.position === s.currentPosition && x.stage === "reflection") : undefined;
  const left = onCancel ? s.stages.filter((x) => x.state === "pending" || (x.state === "current" && x.stage !== "reflection")).length : 0;
  return (
    <form
      className="split"
      noValidate
      onSubmit={(e) => {
        e.preventDefault();
        void act(async () => {
          // Looking back is the part itself: it is done now, not left halfway.
          if (here) await tools.recordFocusEvent({ sessionId: s.id, kind: "stage_complete", position: here.position });
          return tools.finishFocus({ sessionId: s.id, difficulties, reflection, confidence });
        }, onFinished);
      }}
    >
      <div className="stage word-stage">
        <Big>¿Qué te ha costado?</Big>
      </div>
      <div className="split-info">
        <h1 className="ask">Antes de terminar</h1>
        {left > 0 && <p>{countOf(left, "parte quedará", "partes quedarán")} sin hacer, y no pasa nada.</p>}
        <div className="mini-form">
          <label>
            Lo que te ha costado
            <textarea rows={3} value={difficulties} onChange={(e) => setDifficulties(e.target.value)} />
          </label>
          <label>
            Algo más que quieras recordar
            <textarea rows={3} value={reflection} onChange={(e) => setReflection(e.target.value)} />
          </label>
          <fieldset className="q">
            <legend>Cómo de seguro te sientes con esto, de 1 a 5</legend>
            <Picks label="Cómo de seguro te sientes, de 1 a 5" value={confidence} onChange={(n) => setConfidence(n === confidence ? null : n)} options={SURE} />
          </fieldset>
        </div>
        <Problem text={error} />
        <button type="submit" className="btn-go" disabled={busy}>
          Terminar la sesión
        </button>
        {onCancel && (
          <button type="button" className="btn-text" onClick={onCancel}>
            Seguir un poco más
          </button>
        )}
      </div>
    </form>
  );
}
