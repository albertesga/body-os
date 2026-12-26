// A session in progress: its parts and their time on top, and what to do in this one below.
// The time in pause does not count, and nothing is cut when the time of a part is over.
import { useCallback, useEffect, useRef, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { FocusSessionDetail } from "../../../ipc/bindings/learn/FocusSessionDetail";
import type { FocusStage } from "../../../ipc/bindings/learn/FocusStage";
import { tools } from "../../../ipc/learnTools";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Problem, useAct } from "../../../shared/bits";
import { domainLook } from "../labels";
import { ExerciseRun } from "../methods/ExerciseRun";
import { LeaveAsk } from "../methods/LeaveAsk";
import { mmss } from "../session/copy";
import { Big } from "../session/Frame";
import { FocusClose } from "./FocusClose";
import { MaterialPart } from "./MaterialPart";
import { FocusNotes } from "./FocusNotes";
import { partName } from "./parts";

interface Props {
  session: FocusSessionDetail;
  /** Opened to end it. */
  ending?: boolean;
  state: LearnState;
  onFinished: (s: FocusSessionDetail) => void;
  onOpenCard: (id: number) => void;
  onClose: () => void;
}

/** Seconds since the engine counted the time, while the session runs. */
function useExtra(running: boolean, since: number) {
  const [now, setNow] = useState(since);
  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [running]);
  return running ? Math.max(0, Math.floor((now - since) / 1000)) : 0;
}

export function FocusRun(props: Props) {
  const [{ s, at }, setNow] = useState(() => ({ s: props.session, at: Date.now() }));
  const [finishing, setFinishing] = useState(!!props.ending);
  /** What was asked for while there was something written and not saved. */
  const [pending, setPending] = useState<{ go: () => void }>();
  const dirty = useRef(false);
  const onDirty = useCallback((d: boolean) => {
    dirty.current = d;
  }, []);
  const { busy, error, act } = useAct();
  const extra = useExtra(s.running, at);
  const current = s.stages.find((x) => x.position === s.currentPosition);
  const paused = s.status === "paused";
  const update = (next: FocusSessionDetail) => {
    setFinishing(false);
    setNow({ s: next, at: Date.now() });
  };
  const send = (kind: string, position: number | null = null) => act(() => tools.recordFocusEvent({ sessionId: s.id, kind, position }), update);
  const guarded = (go: () => void) => (dirty.current ? setPending({ go }) : go());
  const leave = async () => {
    if (paused || (await send("pause"))) props.onClose();
  };
  const left = s.stages.filter((x) => x.state === "pending");
  return (
    <Layer label="Sesión a medida" closeLabel="Parar y salir" onClose={() => guarded(() => void leave())}>
      <div className="ses" data-domain={domainLook(s.domainId)}>
        <Parts session={s} extra={extra} />
        <div className="ses-notes">
          <Problem text={error} />
          {pending ? (
            <LeaveAsk
              onStay={() => setPending(undefined)}
              onLeave={() => {
                dirty.current = false;
                setPending(undefined);
                pending.go();
              }}
            />
          ) : (
            !finishing && (
              <div className="row part-row">
                {current && !paused && (left.length > 0 || current.stage !== "reflection") && (
                  <>
                    <button type="button" className="btn btn-primary" disabled={busy} onClick={() => guarded(() => (left.length > 0 ? void send("stage_complete", current.position) : setFinishing(true)))}>
                      {left.length > 0 ? `Pasar a ${partName(left[0]!).toLowerCase()}` : "Terminar"}
                    </button>
                    {left.length > 0 && (
                      <button type="button" className="btn-text" disabled={busy} onClick={() => guarded(() => void send("stage_skip", current.position))}>
                        Saltar esta parte
                      </button>
                    )}
                  </>
                )}
                {!paused && (
                  <button type="button" className="btn-text" disabled={busy} onClick={() => void send("pause")}>
                    Parar un momento
                  </button>
                )}
                {(left.length > 0 || paused) && (
                  <button type="button" className="btn-text" disabled={busy} onClick={() => guarded(() => setFinishing(true))}>
                    Terminar ya
                  </button>
                )}
              </div>
            )
          )}
        </div>
        {finishing ? (
          <FocusClose session={s} onFinished={props.onFinished} onCancel={() => setFinishing(false)} />
        ) : (
          <>
            {paused && (
              <div className="split">
                <div className="stage word-stage">
                  <Big>En pausa</Big>
                </div>
                <div className="split-info">
                  <h1 className="ask">{current ? `Ibas por ${partName(current).toLowerCase()}` : "Sesión a medias"}</h1>
                  <p>Este rato no cuenta.</p>
                  <button type="button" className="btn-go" autoFocus disabled={busy} onClick={() => void send("resume")}>
                    Seguir
                  </button>
                </div>
              </div>
            )}
            {/* Kept while paused, so that what is half written is not lost. */}
            {current && (
              <div className="part" hidden={paused}>
                <Part key={current.position} {...props} session={s} stage={current} onDirty={onDirty} />
              </div>
            )}
            {!current && !paused && <NoPart stages={left} busy={busy} onStart={(p) => void send("stage_start", p)} onFinish={() => setFinishing(true)} />}
          </>
        )}
      </div>
    </Layer>
  );
}

function Parts({ session: s, extra }: { session: FocusSessionDetail; extra: number }) {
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
              {partName(x)}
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

function Part(props: Props & { stage: FocusStage; onDirty: (d: boolean) => void }) {
  const { session: s, stage } = props;
  if (stage.stage === "input") return <MaterialPart session={s} state={props.state} onOpenCard={props.onOpenCard} />;
  if (stage.stage === "reflection") return <FocusClose session={s} onFinished={props.onFinished} />;
  return <PracticePart {...props} />;
}

function PracticePart({ session: s, stage, onDirty, onOpenCard }: Props & { stage: FocusStage; onDirty: (d: boolean) => void }) {
  const { domainId } = s;
  const methods = useLoad(useCallback(() => tools.getMethods(domainId), [domainId]));
  const setup = useLoad(useCallback(() => tools.getFocusSetup(domainId), [domainId]));
  const offered = setup.data?.stages.find((x) => x.key === stage.stage)?.methods ?? [];
  const [picked, setPicked] = useState(stage.methodKey);
  const key = picked ?? offered[0]?.key;
  const reg = methods.data;
  const method = reg && [...reg.methods, ...reg.coreMethods].find((m) => m.key === key);
  const assessment = method && reg.assessments.find((a) => a.key === method.assessmentKey);
  if (!method || !assessment)
    return methods.error || setup.error || (reg && setup.data) ? (
      <div className="ses-board">
        <Problem text={methods.error ?? setup.error ?? "Esta parte no tiene ninguna actividad. Puedes saltarla."} />
      </div>
    ) : (
      <p className="loading">Cargando…</p>
    );
  return (
    <ExerciseRun
      key={key}
      domainId={domainId}
      method={method}
      assessment={assessment}
      focus={{ sessionId: s.id, position: stage.position }}
      onDirty={onDirty}
      onOpenCard={onOpenCard}
      aside={
        <>
          {offered.length > 1 && (
            <div className="mini-form">
              <label>
                Actividad
                <select value={key} onChange={(e) => setPicked(e.target.value)}>
                  {offered.map((m) => (
                    <option key={m.key} value={m.key}>
                      {m.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>
          )}
          <FocusNotes session={s} />
        </>
      }
    />
  );
}

function NoPart({ stages, busy, onStart, onFinish }: { stages: FocusStage[]; busy: boolean; onStart: (p: number) => void; onFinish: () => void }) {
  return (
    <div className="ses-board">
      <h1 className="ask">{stages.length > 0 ? "¿Con qué sigues?" : "Has hecho todas las partes"}</h1>
      <div className="row">
        {stages.map((x) => (
          <button key={x.position} type="button" className="btn" disabled={busy} onClick={() => onStart(x.position)}>
            {partName(x)}
          </button>
        ))}
        <button type="button" className="btn btn-primary" onClick={onFinish}>
          Terminar
        </button>
      </div>
    </div>
  );
}
