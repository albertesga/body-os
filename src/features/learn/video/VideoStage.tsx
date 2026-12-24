// The video itself, or the button to go on with it, and where it is.
import { useState } from "react";
import { useOnlineVideos } from "../../../shared/useOnlineVideos";
import { Big } from "../session/Frame";
import { clock } from "../toolLabels";
import type { Playback } from "./usePlayback";

const STEP = 10;

export function VideoStage(props: { title: string; playback: Playback; locked: boolean; busy: boolean; onPlay: (at: number) => void; onPause: () => void }) {
  const { playback: p, title } = props;
  const { attach } = p;
  const online = useOnlineVideos();
  const off = p.kind !== "file" && !online;
  return (
    <div className="stage word-stage film-stage">
      {p.address && p.kind === "file" ? (
        <video
          ref={attach}
          className="player"
          src={p.address}
          aria-label={title}
          controls={!props.locked}
          onLoadedMetadata={(e) => {
            // It starts where it was left, once it says how long it is.
            e.currentTarget.currentTime = p.position;
            void e.currentTarget.play().catch(() => {}); // It waits for its own button.
          }}
          onPlay={() => p.setFilm((f) => ({ ...f, running: true }))}
          onPause={() => p.setFilm((f) => ({ ...f, running: false }))}
          onTimeUpdate={(e) => {
            const position = Math.floor(e.currentTarget.currentTime);
            p.setFilm((f) => (f.position === position ? f : { ...f, position }));
          }}
        />
      ) : p.address ? (
        <iframe
          key={p.jumps}
          className="player"
          src={p.address}
          title={title}
          sandbox="allow-scripts allow-same-origin allow-presentation"
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowFullScreen
        />
      ) : off || props.locked || (p.kind === "outside" && p.running) ? (
        <span />
      ) : (
        <button type="button" className="play" aria-label={p.position > 0 ? `Seguir desde ${clock(p.position)}` : `Ver «${title}»`} disabled={props.busy} onClick={() => props.onPlay(p.position)}>
          <svg viewBox="0 0 24 24" width="64" height="64" fill="currentColor" aria-hidden="true">
            <path d="M7 4v16l14-8z" />
          </svg>
        </button>
      )}
      {!p.address && <Big>{title}</Big>}
      {off && <p className="stage-note">Los vídeos de internet están apagados. Se encienden en Ajustes, Entrenamiento.</p>}
      {p.kind !== "file" && !off && (
        <div className="stage-foot">
          <Clock playback={p} locked={props.locked} onPause={props.onPause} />
          <p>{p.kind === "outside" ? "Se ve en tu navegador. Este reloj avanza a la vez y te avisa de las pausas." : "YouTube no le dice a la app por dónde va, así que este reloj avanza a la vez."} Si se separan, ajústalo.</p>
        </div>
      )}
    </div>
  );
}

function Clock({ playback: p, locked, onPause }: { playback: Playback; locked: boolean; onPause: () => void }) {
  const [text, setText] = useState<string>();
  const save = () => {
    const parts = (text ?? "").trim().split(":").map(Number);
    if (parts.length > 0 && parts.length <= 3 && parts.every((n) => Number.isInteger(n) && n >= 0)) p.adjust(parts.reduce((all, n) => all * 60 + n, 0));
    setText(undefined);
  };
  return (
    <div className="watch-clock">
      <button type="button" aria-label={`Atrasar el reloj ${STEP} segundos`} disabled={locked} onClick={() => p.adjust(p.position - STEP)}>
        −
      </button>
      <input
        aria-label="Minuto del vídeo"
        value={text ?? clock(p.position)}
        disabled={locked}
        onChange={(e) => setText(e.target.value)}
        onBlur={() => text !== undefined && save()}
        onKeyDown={(e) => {
          if (e.key === "Enter") save();
        }}
      />
      <button type="button" aria-label={`Adelantar el reloj ${STEP} segundos`} disabled={locked} onClick={() => p.adjust(p.position + STEP)}>
        +
      </button>
      {p.running && (
        <button type="button" className="btn btn-outline" onClick={onPause}>
          Parar
        </button>
      )}
    </div>
  );
}
