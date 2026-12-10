import { useEffect, useRef, useState } from "react";
import { formatNumber } from "../../shared/units";

/** Start, stop and reset; on stop it hands the time (tenths of a second) to the form,
 * which keeps it editable. */
export function Stopwatch(props: { onStop: (seconds: number) => void }) {
  const [running, setRunning] = useState(false);
  const [elapsed, setElapsed] = useState(0);
  const start = useRef(0);

  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => setElapsed((Date.now() - start.current) / 1000), 100);
    return () => clearInterval(t);
  }, [running]);

  function toggle() {
    if (running) {
      const s = Math.round(((Date.now() - start.current) / 1000) * 10) / 10;
      setElapsed(s);
      setRunning(false);
      props.onStop(s);
    } else {
      start.current = Date.now() - elapsed * 1000;
      setRunning(true);
    }
  }

  return (
    <div className="stopwatch" role="group" aria-label="Cronómetro">
      <output aria-live="off" className="stopwatch-time">
        {formatNumber(Math.floor(elapsed * 10) / 10)} s
      </output>
      <button type="button" className={running ? "btn" : "btn btn-primary"} onClick={toggle}>
        {running ? "Parar" : elapsed > 0 ? "Seguir" : "Iniciar"}
      </button>
      <button
        type="button"
        className="btn btn-ghost"
        disabled={running || elapsed === 0}
        onClick={() => {
          setElapsed(0);
        }}
      >
        Reiniciar
      </button>
    </div>
  );
}
