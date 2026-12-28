// Opens over the app what the user chose to study: a guided session, a round of one exercise
// or the reviews of the day. It is composed in Rust.
import { useEffect, useRef, useState } from "react";
import { api, errorMessage } from "../../../ipc/api";
import { Layer } from "../../../shared/Layer";
import { FORMATS } from "../formats";
import { LONGEST } from "../Sizes";
import { SessionPlayer, type Run } from "./SessionPlayer";
import { useCanSpeak } from "./speech";
import { reviewStep } from "./steps";
import type { WorkshopTarget } from "../workshop/WorkshopLayer";

/** What Aprender composes: questions and cards, one after another. */
export type Composed =
  | { kind: "session"; domainId: string; minutes: number; moduleKey?: string | null; blockId?: number | null }
  | { kind: "round"; domainId: string; format: string }
  | { kind: "review" };
export type StudyTarget = Composed | ({ kind: "workshop" } & WorkshopTarget);

const SHORTEST = 5;
const NOTHING_DUE = "No quedan repasos para hoy.";
const newSeed = () => Math.floor(Math.random() * 2 ** 31);

async function compose(t: Composed, audio: boolean): Promise<Run> {
  if (t.kind === "session") {
    const r = await api.startStudy({ domainId: t.domainId, moduleKey: t.moduleKey ?? null, minutes: Math.min(LONGEST, t.minutes), seed: newSeed(), audio });
    return { kind: "session", title: r.title, domainId: r.domainId, steps: r.steps, sessionId: r.sessionId, blockId: t.blockId, note: r.note };
  }
  if (t.kind === "round") {
    const r = await api.composeRound({ format: t.format, domainId: t.domainId, count: null, seed: newSeed() });
    return { kind: "round", title: FORMATS[t.format]?.name ?? "Ejercicio", domainId: t.domainId, steps: r.steps };
  }
  const queue = await api.getReviewQueue();
  const steps = queue.items.map(reviewStep);
  const domains = Object.fromEntries(queue.items.map((q, i) => [steps[i]!.id, q.domainId]));
  return { kind: "review", title: "Repasos de hoy", domainId: queue.items[0]?.domainId ?? "", steps, domains };
}

export function SessionLayer(props: { target: Composed; onExit: () => void }) {
  const audio = useCanSpeak();
  const [run, setRun] = useState<{ key: number; run: Run }>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const started = useRef(false);
  const left = useRef(false);

  const begin = async (target: Composed) => {
    setBusy(true);
    setError(undefined);
    try {
      const next = await compose(target, audio);
      // Closed while it was being composed: the session is not left open.
      if (left.current && next.sessionId !== undefined) return void (await api.finishStudy({ session_id: next.sessionId, block_id: null, completed: false }));
      if (next.steps.length === 0) setError(target.kind === "review" ? NOTHING_DUE : "Ahora mismo no hay nada que practicar aquí.");
      else setRun((r) => ({ key: (r?.key ?? 0) + 1, run: next }));
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  // Once, also when React mounts it twice while developing: starting a session writes it down.
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void begin(props.target);
  });
  const exit = () => {
    left.current = true;
    props.onExit();
  };
  const close = useRef(exit);
  const again = () => {
    const t = props.target;
    void begin(t.kind === "session" ? { kind: "session", domainId: t.domainId, minutes: SHORTEST } : t);
  };

  return (
    <Layer label={run?.run.title ?? "Sesión de estudio"} closeLabel={run ? "Salir de la sesión" : undefined} onClose={() => close.current()}>
      {run ? (
        <SessionPlayer key={run.key} run={run.run} closeRef={close} againBusy={busy} againError={error} onAgain={again} onExit={exit} />
      ) : error ? (
        <div className="layer-form stack">
          <p className="fb" role="alert">
            {error}
          </p>
          <button type="button" className="btn btn-primary" onClick={exit}>
            Volver
          </button>
        </div>
      ) : (
        <p className="loading">Preparando la sesión…</p>
      )}
    </Layer>
  );
}
