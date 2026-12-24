// Kitchen timers: one per step, and they keep running while another step is on screen.
import { useEffect, useState } from "react";

type Timer = { total: number; left: number; end: number | null };
export type TimerView = { step: number; left: number; running: boolean; over: boolean; started: boolean };

export function useTimers(now: () => number = Date.now) {
  const [timers, setTimers] = useState<Record<number, Timer>>({});
  const [t, setT] = useState(now);
  const running = Object.values(timers).some((x) => x.end !== null && x.end > t);
  useEffect(() => {
    if (!running) return;
    const id = setInterval(() => setT(now()), 250);
    return () => clearInterval(id);
  }, [running, now]);

  const view = (step: number, minutes: number): TimerView => {
    const x = timers[step];
    const left = x ? (x.end === null ? x.left : Math.max(0, Math.ceil((x.end - t) / 1000))) : minutes * 60;
    return { step, left, running: x?.end != null && left > 0, over: x !== undefined && left === 0, started: x !== undefined };
  };
  const press = (step: number, minutes: number) => {
    const at = now();
    const { left, running: on, over } = view(step, minutes);
    setT(at);
    setTimers((all) => {
      if (over) return Object.fromEntries(Object.entries(all).filter(([k]) => Number(k) !== step));
      return { ...all, [step]: { total: minutes * 60, left, end: on ? null : at + left * 1000 } };
    });
  };
  return { view, press };
}
