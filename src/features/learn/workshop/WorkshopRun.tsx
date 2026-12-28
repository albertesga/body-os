// A workshop session in progress. The practice happens in another program, so nothing here is
// cut when its time is over, and what is ticked or written saves itself.
import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../../../ipc/api";
import type { WorkshopEnd } from "../../../ipc/bindings/learn/WorkshopEnd";
import type { WorkshopRun as Run } from "../../../ipc/bindings/learn/WorkshopRun";
import type { WorkshopView } from "../../../ipc/bindings/learn/WorkshopView";
import type { Documentary } from "../../../ipc/bindings/learn/Documentary";
import { tools } from "../../../ipc/learnTools";
import { Problem, useAct } from "../../../shared/bits";
import { Layer } from "../../../shared/Layer";
import { FilmNotice, FilmStage, useFilmPlayer } from "../FilmPlayer";
import { Parts, useExtra } from "../focus/SessionParts";
import { domainLook, lowerFirst } from "../labels";
import { Big } from "../session/Frame";
import { Previous } from "./WorkshopLayer";

const NAMES: Record<string, string> = { input: "Ver", application: "Practicar", reflection: "Cerrar" };
const NEXT: Record<string, string> = { application: "Pasar a la práctica", reflection: "He terminado la práctica" };
const SAVE_AFTER = 1000;

/** Ticked steps and text, saved a moment after each change and before moving on. */
function useWork(run: Run) {
  const id = run.session.id;
  const [work, setWork] = useState({ steps: run.steps, note: run.note });
  const [error, setError] = useState<string>();
  const latest = useRef(work);
  const saved = useRef(work);
  const save = useCallback(async () => {
    const now = latest.current;
    if (now === saved.current) return true;
    try {
      await tools.saveWorkshop({ sessionId: id, ...now });
      saved.current = now;
      setError(undefined);
      return true;
    } catch (e) {
      setError(errorMessage(e));
      return false;
    }
  }, [id]);
  const change = (next: Partial<typeof work>) => {
    latest.current = { ...latest.current, ...next };
    setWork(latest.current);
  };
  useEffect(() => {
    const t = setTimeout(() => void save(), SAVE_AFTER);
    return () => clearTimeout(t);
  }, [work, save]);
  return { ...work, error, save, change };
}
type Work = ReturnType<typeof useWork>;

export function WorkshopRun(props: { view: WorkshopView; run: Run; blockId: number | null; ending?: boolean; onFinished: (e: WorkshopEnd) => void; onClose: () => void }) {
  const { view: v } = props;
  const [{ s, at }, setNow] = useState(() => ({ s: props.run.session, at: Date.now() }));
  const [ending, setEnding] = useState(!!props.ending);
  const work = useWork(props.run);
  const { busy, error, act } = useAct();
  const extra = useExtra(s.running, at);
  const paused = s.status === "paused";
  const current = s.stages.find((x) => x.position === s.currentPosition);
  const left = s.stages.filter((x) => x.state === "pending");
  const next = left[0];
  const practised = s.stages.some((x) => x.stage === "application" && x.state === "done");

  const send = (kind: string, position: number | null = null) => act(() => tools.recordWorkshop({ sessionId: s.id, kind, position }), (r) => setNow({ s: r.session, at: Date.now() }));
  const finish = async () => {
    if (await work.save()) await act(() => tools.finishWorkshop({ session_id: s.id, block_id: props.blockId }), props.onFinished);
  };
  const leave = async () => {
    if ((await work.save()) && (paused || (await send("pause")))) props.onClose();
  };
  return (
    <Layer label={`Taller: ${v.title}`} closeLabel="Parar y salir" onClose={() => void leave()}>
      <div className="ses" data-domain={domainLook(v.domainId)}>
        <Parts session={s} extra={extra} name={(x) => NAMES[x.stage] ?? x.label} />
        <div className="ses-notes">
          <Problem text={error ?? work.error} />
          {!paused && !ending && current && current.stage !== "reflection" && (
            <div className="row part-row">
              {next && (
                <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void send("stage_complete", current.position)}>
                  {NEXT[next.stage]}
                </button>
              )}
              {current.stage === "input" && (
                <button type="button" className="btn-text" disabled={busy} onClick={() => void send("stage_skip", current.position)}>
                  Saltar el vídeo
                </button>
              )}
              <button type="button" className="btn-text" disabled={busy} onClick={() => void send("pause")}>
                Parar un momento
              </button>
              <button type="button" className="btn-text" disabled={busy} onClick={() => setEnding(true)}>
                Dejarlo aquí
              </button>
            </div>
          )}
        </div>
        {ending ? (
          <Close view={v} work={work} busy={busy} unfinished={!practised} onFinish={() => void finish()} onBack={() => setEnding(false)} />
        ) : paused ? (
          <div className="split">
            <div className="stage word-stage">
              <Big>En pausa</Big>
            </div>
            <div className="split-info">
              <h1 className="ask">{v.title}</h1>
              <p>Este rato no cuenta.</p>
              <button type="button" className="btn-go" autoFocus disabled={busy} onClick={() => void send("resume")}>
                Seguir
              </button>
              <button type="button" className="btn-text" disabled={busy} onClick={() => setEnding(true)}>
                Dejarlo aquí
              </button>
            </div>
          </div>
        ) : current?.stage === "input" ? (
          <Watch video={v.video} />
        ) : current?.stage === "application" ? (
          <Practice view={v} work={work} />
        ) : (
          <Close view={v} work={work} busy={busy} onFinish={() => void finish()} />
        )}
      </div>
    </Layer>
  );
}

function Watch({ video }: { video: Documentary | null }) {
  if (video) return <Film film={video} />;
  return (
    <div className="split">
      <div className="stage word-stage">
        <Big>Sin vídeo</Big>
      </div>
      <div className="split-info">
        <h1 className="ask">Este vídeo ya no está disponible</h1>
        <p>Pasa a la práctica: los pasos no dependen de él.</p>
      </div>
    </div>
  );
}

function Film({ film: f }: { film: Documentary }) {
  const p = useFilmPlayer(f);
  return (
    <div className="split">
      <FilmStage p={p} />
      <div className="split-info">
        <h1 className={p.player ? undefined : "sr-only"}>{f.title}</h1>
        <p className="lead">{f.about}</p>
        <FilmNotice p={p} />
        {f.questions.length > 0 && (
          <section aria-label="Preguntas">
            <h2>Mientras lo ves</h2>
            <ol className="film-questions">
              {f.questions.map((q) => (
                <li key={q}>{q}</li>
              ))}
            </ol>
          </section>
        )}
        <p className="muted">Si no puedes verlo, pasa a la práctica: los pasos no dependen de él.</p>
      </div>
    </div>
  );
}

function Practice({ view: v, work }: { view: WorkshopView; work: Work }) {
  return (
    <div className="ses-board">
      <h1 className="ask">{v.title}</h1>
      <Previous view={v} />
      <ol className="ws-steps">
        {v.steps.map((text, i) => (
          <li key={text}>
            <label>
              <input
                type="checkbox"
                checked={work.steps.includes(i)}
                onChange={(e) => work.change({ steps: e.target.checked ? [...work.steps, i].sort((a, b) => a - b) : work.steps.filter((x) => x !== i) })}
              />
              <span>{text}</span>
            </label>
          </li>
        ))}
      </ol>
      {v.alternative && (
        <p className="ws-alternative">
          <b>Si tu edición de Live no lo trae:</b> {v.alternative}
        </p>
      )}
      <p>
        <b>Al acabar tienes:</b> {lowerFirst(v.result)}.
      </p>
      <Note work={work} />
    </div>
  );
}

function Note({ work }: { work: Work }) {
  return (
    <div className="mini-form">
      <label>
        Apuntes para la próxima sesión
        <textarea rows={4} maxLength={5000} value={work.note} placeholder="Nombre, tempo, tono y qué falta" onChange={(e) => work.change({ note: e.target.value })} onBlur={() => void work.save()} />
      </label>
    </div>
  );
}

function Close(props: { view: WorkshopView; work: Work; busy: boolean; unfinished?: boolean; onFinish: () => void; onBack?: () => void }) {
  const { view: v } = props;
  return (
    <div className="split">
      <div className="stage word-stage">
        <Big>¿Qué ha quedado?</Big>
      </div>
      <div className="split-info">
        <h1 className="ask">{props.unfinished ? "Dejarlo aquí" : "Antes de cerrar"}</h1>
        {props.unfinished ? <p>Sin terminar la práctica no se da por hecha. Lo que apuntes se queda guardado.</p> : <p>Guarda el proyecto en Live. Deberías tener: {lowerFirst(v.result)}.</p>}
        <Note work={props.work} />
        <button type="button" className="btn-go" disabled={props.busy} onClick={props.onFinish}>
          Terminar la sesión
        </button>
        {props.onBack && (
          <button type="button" className="btn-text" onClick={props.onBack}>
            Seguir un poco más
          </button>
        )}
      </div>
    </div>
  );
}
