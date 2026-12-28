// The player of a video of the catalog. Nothing is asked of the internet until the user presses
// it, and the local bridge page is the only one that can show it.
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Documentary } from "../../ipc/bindings/learn/Documentary";
import type { DocumentaryPage } from "../../ipc/bindings/DocumentaryPage";
import { useOnlineVideos } from "../../shared/useOnlineVideos";
import { longDate } from "./labels";
import { Big } from "./session/Frame";

/** The local page plays YouTube videos; the rest are seen on their own site. */
const isYouTube = (f: Documentary) => f.watch?.url.startsWith("https://www.youtube.com/watch?v=") ?? false;

export function useFilmPlayer(f: Documentary) {
  const online = useOnlineVideos();
  const [player, setPlayer] = useState<string>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  const play = async () => {
    if (navigator.onLine === false) return setError("Parece que no hay conexión a internet.");
    setBusy(true);
    setError(undefined);
    try {
      setPlayer(await api.getDocumentaryPlayer(f.key));
    } catch (e) {
      setError(errorMessage(e));
    }
    setBusy(false);
  };
  const open = (page: DocumentaryPage) => void api.openDocumentaryPage(f.key, page).catch((e) => setError(errorMessage(e)));
  return { film: f, online, playsHere: isYouTube(f), player, error, busy, play, open, close: () => setPlayer(undefined) };
}
export type FilmPlayer = ReturnType<typeof useFilmPlayer>;

/** To its page, only when the videos of the internet are on. */
export const Outside = ({ p }: { p: FilmPlayer }) =>
  p.film.watch && p.online ? (
    <button type="button" className="btn btn-outline" onClick={() => p.open("watch")}>
      Abrir en el navegador
    </button>
  ) : null;

export function FilmStage({ p }: { p: FilmPlayer }) {
  const { film: f } = p;
  return (
    <div className="stage word-stage film-stage">
      {p.player ? (
        <iframe
          className="player"
          src={p.player}
          title={f.title}
          sandbox="allow-scripts allow-same-origin allow-presentation"
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowFullScreen
        />
      ) : p.online && p.playsHere ? (
        <button type="button" className="play" aria-label={`Ver «${f.title}»`} disabled={p.busy} onClick={() => void p.play()}>
          <svg viewBox="0 0 24 24" width="64" height="64" fill="currentColor" aria-hidden="true">
            <path d="M7 4v16l14-8z" />
          </svg>
        </button>
      ) : (
        <span />
      )}
      {p.player ? (
        <div className="stage-foot">
          <p>¿No se ve el vídeo?</p>
          <Outside p={p} />
          <button type="button" className="btn btn-outline" onClick={p.close}>
            Cerrar el vídeo
          </button>
        </div>
      ) : (
        <Big>{f.title}</Big>
      )}
    </div>
  );
}

/** Why it cannot be seen, or who will know that it is. */
export function FilmNotice({ p }: { p: FilmPlayer }) {
  const { watch } = p.film;
  return (
    <>
      {p.error && (
        <div className="banner banner-error" role="alert">
          <p>{p.error}</p>
          {!p.player && <Outside p={p} />}
        </div>
      )}
      {watch && !p.online && <p className="muted">Los vídeos de internet están apagados. Se encienden en Ajustes, Entrenamiento.</p>}
      {watch && p.online && p.playsHere && !p.player && (
        <p className="muted small">
          Se ve en YouTube, en el canal de {watch.channel}, que recibirá tu dirección IP.{watch.until ? ` Disponible hasta el ${longDate(watch.until)}.` : ""}
        </p>
      )}
    </>
  );
}
