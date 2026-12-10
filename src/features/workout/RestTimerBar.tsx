import { useEffect, useState } from "react";
import type { RestTimer } from "../../ipc/bindings/RestTimer";
import { formatDuration } from "../../shared/units";

/** Remaining seconds of a timer derived from its completion instant. */
export function remainingS(timer: RestTimer, nowMs: number): number {
  const end = Date.parse(timer.started_at) + timer.duration_s * 1000;
  return Math.max(0, Math.ceil((end - nowMs) / 1000));
}

export function RestTimerBar(props: { timer: RestTimer; exerciseName: string; now?: () => number; onAdjust: (steps: number) => void; onSkip: () => void }) {
  const now = props.now ?? Date.now;
  const [t, setT] = useState(now());
  useEffect(() => {
    const id = setInterval(() => setT(now()), 1000);
    return () => clearInterval(id);
  }, [now]);
  const left = remainingS(props.timer, t);
  const done = left === 0;
  return (
    <section className={`rest-timer${done ? " rest-done" : ""}`} aria-label="Descanso">
      <div>
        <p className="eyebrow">Descanso · {props.exerciseName}</p>
        <p className="rest-time" role="timer" aria-live={done ? "assertive" : "off"}>
          {done ? "Descanso terminado" : formatDuration(left)}
        </p>
      </div>
      <div className="sheet-actions">
        <button type="button" className="btn btn-ghost" onClick={() => props.onAdjust(-1)} aria-label="Restar 15 segundos">
          −15 s
        </button>
        <button type="button" className="btn btn-ghost" onClick={() => props.onAdjust(1)} aria-label="Sumar 15 segundos">
          +15 s
        </button>
        <button type="button" className="btn" onClick={props.onSkip}>
          {done ? "Cerrar" : "Saltar descanso"}
        </button>
      </div>
    </section>
  );
}
