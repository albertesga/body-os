// Watching a video of a source: how to watch it, the video with its notes and pauses, and what
// is left of it at the end. Watching never counts as learnt.
import { useCallback, useState } from "react";
import type { LearnState } from "../../../ipc/bindings/LearnState";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import type { VideoSession } from "../../../ipc/bindings/learn/VideoSession";
import type { VideoSetup } from "../../../ipc/bindings/learn/VideoSetup";
import { tools } from "../../../ipc/learnTools";
import { Fold } from "../../../shared/Fold";
import { Layer } from "../../../shared/Layer";
import { useLoad } from "../../../shared/useLoad";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Big } from "../session/Frame";
import { clock } from "../toolLabels";
import { VideoClose } from "./VideoClose";
import { Watch } from "./Watch";

type Props = { sourceId: number; at?: number; state: LearnState; onClose: () => void; onOpenCard: (id: number) => void };

const pending = () => tools.getVideosPending();

export function VideoLayer(props: Props) {
  const { sourceId } = props;
  const source = useLoad(useCallback(() => tools.getSource(sourceId), [sourceId]));
  const halfway = useLoad(pending);
  const [session, setSession] = useState<VideoSession>();
  const [ended, setEnded] = useState<number>();
  const sheet = source.data;
  const error = source.error ?? halfway.error;
  const title = sheet?.detail.source.title ?? "Vídeo";
  return (
    <Layer label={title} onClose={props.onClose}>
      {error ? (
        <div className="layer-form">
          <Problem text={error} />
        </div>
      ) : !sheet?.player || !halfway.data ? (
        <p className="loading">Cargando…</p>
      ) : ended !== undefined ? (
        <VideoClose sessionId={ended} state={props.state} onDone={props.onClose} onOpenCard={props.onOpenCard} />
      ) : session ? (
        <Watch sheet={sheet} player={sheet.player} session={session} at={props.at} onSession={setSession} onEnded={setEnded} />
      ) : (
        <Start sheet={sheet} state={props.state} open={halfway.data.open} at={props.at} onStart={setSession} onEnded={setEnded} />
      )}
    </Layer>
  );
}

const EVERY = [5, 10, 15, 20];

function Start(props: { sheet: SourceSheet; state: LearnState; open: VideoSession | null; at?: number; onStart: (s: VideoSession) => void; onEnded: (id: number) => void }) {
  const { sheet, state, open } = props;
  const source = sheet.detail.source;
  const domains = state.domains.filter((d) => state.settings?.domains.includes(d.id));
  const [domainId, setDomainId] = useState(open?.domainId ?? domains[0]?.id ?? "");
  const setup = useLoad(useCallback(() => tools.getVideoSetup(domainId), [domainId]));
  const [every, setEvery] = useState<number>();
  const [aim, setAim] = useState("");
  const [keys, setKeys] = useState<string[]>();
  const { busy, error, act } = useAct();
  const s = setup.data;
  // Zero is watching it without stopping.
  const minutes = every ?? s?.pauseIntervalMinutes ?? 0;
  const chosen = keys ?? usual(s);
  if (open)
    return (
      <Halfway title={open.sourceTitle} busy={busy} error={error} same={open.sourceId === source.id} at={open.positionSeconds} mark={props.at} onGo={() => props.onStart(open)} onEnd={() => void act(() => tools.finishVideo(open.id, "", open.positionSeconds), (c) => (open.sourceId === source.id ? props.onEnded(c.session.id) : props.onStart(c.session)))} />
    );
  const options = [...new Set([...EVERY, minutes].filter((n) => n > 0))].sort((a, b) => a - b);
  return (
    <div className="split" data-domain="study">
      <div className="stage word-stage">
        <Big>{source.title}</Big>
      </div>
      <form
        className="split-info mini-form"
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void act(() => tools.startVideo({ sourceId: source.id, domainId, objective: aim, pauseIntervalMinutes: minutes || null, activityKeys: minutes ? chosen : [] }), props.onStart);
        }}
      >
        <h1>Cómo quieres verlo</h1>
        <div>
          <Picks
            label="Pausas"
            value={minutes}
            onChange={setEvery}
            options={[{ id: 0, label: "Seguido" }, ...options.map((n) => ({ id: n, label: `Con pausas cada ${n} min` }))]}
          />
          <p className="muted">{minutes ? "En cada pausa intentas recordar lo que has visto y después lees tus notas." : "Sin pausas. Puedes tomar notas igual."}</p>
        </div>
        {domains.length > 1 && (
          <label>
            Para qué tema
            <select value={domainId} onChange={(e) => setDomainId(e.target.value)}>
              {domains.map((d) => (
                <option key={d.id} value={d.id}>
                  {d.name}
                </option>
              ))}
            </select>
          </label>
        )}
        <label>
          Qué quieres sacar de él
          <textarea rows={2} value={aim} placeholder="Puedes dejarlo en blanco" onChange={(e) => setAim(e.target.value)} />
        </label>
        {minutes > 0 && s && (
          <Fold summary="Qué hacer en las pausas">
            {s.types.map((t) => (
              <label key={t.key} className="wk-check">
                <input type="checkbox" checked={chosen.includes(t.key)} onChange={(e) => setKeys(e.target.checked ? [...chosen, t.key] : chosen.filter((k) => k !== t.key))} />
                {t.label}
              </label>
            ))}
          </Fold>
        )}
        <Problem text={error ?? setup.error} />
        <button type="submit" className="btn-go" disabled={busy || !s}>
          Empezar{props.at ? ` en ${clock(props.at)}` : ""}
        </button>
      </form>
    </div>
  );
}

/** Remembering and guessing what comes next: the two that go with any video. */
const usual = (s: VideoSetup | undefined) => {
  const both = (s?.types ?? []).filter((t) => t.key === "pause_recall" || t.key === "predict").map((t) => t.key);
  return both.length > 0 ? both : (s?.types ?? []).slice(0, 1).map((t) => t.key);
};

function Halfway(props: { title: string; same: boolean; at: number; mark?: number; busy: boolean; error?: string; onGo: () => void; onEnd: () => void }) {
  return (
    <div className="split" data-domain="study">
      <div className="stage word-stage">
        <Big>{props.title}</Big>
      </div>
      <div className="split-info">
        <h1>{props.same ? "Lo dejaste a medias" : `Tienes a medias «${props.title}»`}</h1>
        <p className="lead">{props.same ? `Ibas por ${clock(props.at)}. Tus notas siguen aquí.` : "Termínalo para empezar este. Tus notas no se pierden."}</p>
        <Problem text={props.error} />
        {props.same && (
          <button type="button" className="btn-go" onClick={props.onGo}>
            Seguir por {clock(props.mark ?? props.at)}
          </button>
        )}
        <button type="button" className={props.same ? "btn" : "btn-go"} disabled={props.busy} onClick={props.onEnd}>
          {props.same ? "Darlo por terminado" : `Terminar «${props.title}»`}
        </button>
      </div>
    </div>
  );
}
