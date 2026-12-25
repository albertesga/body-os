import { useEffect, useRef, useState } from "react";
import { mmss } from "./copy";

/** A short tone made by the system: no audio files and no network. */
const beep = () => {
  try {
    const ctx = new AudioContext();
    const osc = ctx.createOscillator();
    osc.connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.25);
    osc.onended = () => void ctx.close();
  } catch {
    // No audio: the end of the time is also written.
  }
};

/** Countdown that can be paused. `auto` starts it by itself. */
export function Timer({ seconds, onEnd, auto = false }: { seconds: number; onEnd: () => void; auto?: boolean }) {
  const [left, setLeft] = useState(seconds);
  const [running, setRunning] = useState(auto);
  const end = useRef(onEnd);
  useEffect(() => {
    end.current = onEnd;
  });
  useEffect(() => {
    if (!running) return;
    const until = Date.now() + left * 1000;
    const t = setInterval(() => {
      const rest = Math.max(0, Math.round((until - Date.now()) / 1000));
      setLeft(rest);
      if (rest === 0) {
        setRunning(false);
        beep();
        end.current();
      }
    }, 250);
    return () => clearInterval(t);
    // `left` is only the starting point of each run.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running]);
  return (
    <div className="ses-timer">
      <p role="timer" aria-label="Tiempo restante">
        {mmss(left)}
      </p>
      <button type="button" className="btn" onClick={() => (left === 0 ? setLeft(seconds) : setRunning(!running))}>
        {running ? "Pausar" : left === 0 ? "Otra vez" : auto || left < seconds ? "Seguir" : "Empezar a hablar"}
      </button>
    </div>
  );
}
