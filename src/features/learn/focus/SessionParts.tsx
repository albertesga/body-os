// The clock of a session: its parts, how long each one takes and the time so far.
import { useEffect, useState } from "react";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import type { FocusStage } from "../../../ipc/bindings/learn/FocusStage";
import { mmss } from "../session/copy";

/** Seconds since the engine counted the time, while the session runs. */
export function useExtra(running: boolean, since: number) {
  const [now, setNow] = useState(since);
  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [running]);
  return running ? Math.max(0, Math.floor((now - since) / 1000)) : 0;
}

export function Parts({ session: s, extra, name }: { session: FocusSessionDetail; extra: number; name: (x: FocusStage) => string }) {
  const spent = s.activeSeconds + extra;
  return (
    <div className="ses-steps">
      <ol aria-label="Partes de la sesión">
        {s.stages.map((x) => {
          const here = x.position === s.currentPosition;
          const seconds = x.activeSeconds + (here ? extra : 0);
          const done = x.state === "done" || x.state === "skipped";
          return (
            <li key={x.position} aria-current={here ? "step" : undefined} style={{ flexGrow: x.plannedMinutes }}>
              <i>
                <b style={{ width: `${done ? 100 : Math.min(100, (seconds / (x.plannedMinutes * 60)) * 100)}%` }} />
              </i>
              {name(x)}
              {here && `, ${mmss(seconds)} de ${x.plannedMinutes}:00`}
            </li>
          );
        })}
      </ol>
      <p role="timer" aria-label="Tiempo de la sesión">
        {mmss(spent)} de {s.plannedMinutes}:00
      </p>
    </div>
  );
}
