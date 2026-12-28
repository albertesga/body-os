// An hour of learning by doing: what the session is, the video, the practice in the other
// program and what is left of it. It goes on where it was left.
import { useCallback, useState } from "react";
import type { WorkshopEnd } from "../../../ipc/bindings/learn/WorkshopEnd";
import type { WorkshopRun as Run } from "../../../ipc/bindings/learn/WorkshopRun";
import type { WorkshopView } from "../../../ipc/bindings/learn/WorkshopView";
import { tools } from "../../../ipc/learnTools";
import { Problem, useAct } from "../../../shared/bits";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { domainLook, lowerFirst } from "../labels";
import { Big } from "../session/Frame";
import { WorkshopRun } from "./WorkshopRun";

export interface WorkshopTarget {
  domainId: string;
  /** Without it, the one left halfway or the next one. */
  moduleKey?: string | null;
  /** Session of the week it is started from. */
  blockId?: number | null;
}

export function WorkshopLayer(props: { target: WorkshopTarget; ending?: boolean; onExit: () => void }) {
  const [target, setTarget] = useState(props.target);
  // Another session starts from scratch.
  return <OneWorkshop key={target.moduleKey ?? ""} target={target} ending={props.ending} onExit={props.onExit} onOpen={(moduleKey) => setTarget({ domainId: target.domainId, moduleKey })} />;
}

function OneWorkshop(props: { target: WorkshopTarget; ending?: boolean; onExit: () => void; onOpen: (moduleKey: string) => void }) {
  const { domainId, moduleKey, blockId } = props.target;
  const load = useLoad(useCallback(() => tools.getWorkshop(domainId, moduleKey ?? null), [domainId, moduleKey]));
  const [run, setRun] = useState<Run>();
  const [end, setEnd] = useState<WorkshopEnd>();
  const v = load.data;
  const open = run ?? v?.open;
  if (v && open && !end) return <WorkshopRun view={v} run={open} blockId={blockId ?? null} ending={props.ending} onFinished={setEnd} onClose={props.onExit} />;
  return (
    <Layer label={v ? `Taller: ${v.title}` : "Taller"} onClose={props.onExit}>
      {end && v ? (
        <Ended view={v} end={end} onOpen={props.onOpen} onDone={props.onExit} />
      ) : v ? (
        <Intro view={v} onStarted={setRun} onOpen={props.onOpen} />
      ) : load.error ? (
        <div className="layer-form">
          <Problem text={load.error} />
        </div>
      ) : (
        <p className="loading">Cargando…</p>
      )}
    </Layer>
  );
}

function Intro({ view: v, onStarted, onOpen }: { view: WorkshopView; onStarted: (r: Run) => void; onOpen: (moduleKey: string) => void }) {
  const { busy, error, act } = useAct();
  const other = v.otherOpen;
  return (
    <div className="split" data-domain={domainLook(v.domainId)}>
      <div className="stage word-stage">
        <Big>{v.title}</Big>
        <p className="stage-note">
          {v.block}. Sesión {v.order} de {v.total}.
        </p>
      </div>
      <div className="split-info">
        <h1 className="sr-only">{v.title}</h1>
        <ul className="pills">
          <li>{v.style}</li>
          <li>{v.videoMinutes} min de vídeo</li>
          <li>{v.practiceMinutes} min de práctica</li>
          {v.done && <li>Hecha</li>}
        </ul>
        <p className="lead">{v.description}</p>
        <Previous view={v} />
        <section>
          <h2>Al acabar tienes</h2>
          <p>{v.result}.</p>
        </section>
        <Problem text={error} />
        {other ? (
          <>
            <p>Tienes a medias «{other.title}». Síguela o termínala antes de empezar esta.</p>
            <button type="button" className="btn-go" onClick={() => onOpen(other.moduleKey)}>
              Seguir con «{other.title}»
            </button>
          </>
        ) : (
          <button type="button" className="btn-go" autoFocus disabled={busy} onClick={() => void act(() => tools.startWorkshop(v.domainId, v.moduleKey), onStarted)}>
            {v.done ? "Repetir" : "Empezar"}
          </button>
        )}
      </div>
    </div>
  );
}

/** What the user wrote the last time they worked on this song. */
export function Previous({ view: v }: { view: WorkshopView }) {
  if (!v.previous) return null;
  return (
    <section className="ws-previous" aria-label="Lo que apuntaste">
      <h2>Lo que apuntaste en «{v.previous.title}»</h2>
      <p>{v.previous.text}</p>
    </section>
  );
}

function Ended({ view: v, end, onOpen, onDone }: { view: WorkshopView; end: WorkshopEnd; onOpen: (moduleKey: string) => void; onDone: () => void }) {
  const { next } = end;
  return (
    <div className="split" data-domain={domainLook(v.domainId)}>
      <div className="stage word-stage">
        <Big>{end.done ? "Hecha" : "A medias"}</Big>
        <p className="stage-note">
          {end.minutes > 0 ? `${end.minutes} min` : "Menos de un minuto"}. Las pausas no cuentan.
        </p>
      </div>
      <div className="split-info">
        <h1 className="ask" role="status">
          {v.title}
        </h1>
        {end.done ? (
          <>
            <p className="lead">Tienes: {lowerFirst(end.result)}.</p>
            <p>Sus tarjetas ya están en tu biblioteca y saldrán al repasar.</p>
          </>
        ) : (
          <p className="lead">Sin la práctica no se da por hecha: puedes repetirla cuando quieras. Lo que has apuntado queda guardado.</p>
        )}
        {next && end.done && (
          <p>
            La siguiente es <b>{next.title}</b>.
          </p>
        )}
        {!next && <p>Has hecho todas las sesiones.</p>}
        <button type="button" className="btn-go" autoFocus onClick={onDone}>
          Listo
        </button>
        {next && end.done && (
          <button type="button" className="btn-text" onClick={() => onOpen(next.moduleKey)}>
            Ver la siguiente
          </button>
        )}
      </div>
    </div>
  );
}
