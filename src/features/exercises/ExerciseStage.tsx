// The big picture of the exercise sheet and of the guided session: the movement, and on
// demand the YouTube tutorial in its place. Nothing is requested from YouTube until "Ver
// tutorial"; the player lives in a page served by the app itself (see tutorials.rs).
import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { Tutorial } from "../../ipc/bindings/Tutorial";
import { ExerciseMotion } from "../../shared/ExerciseMotion";
import { useOnlineVideos } from "../../shared/useOnlineVideos";

type Player = { video: Tutorial } & ({ url: string } | { error: string });

/** Give it the exercise id as `key`: another exercise starts without the player. */
export function ExerciseStage(props: { exercise: Exercise }) {
  const { exercise } = props;
  const online = useOnlineVideos();
  const [player, setPlayer] = useState<Player>();
  const [busy, setBusy] = useState(false);
  const main = online ? exercise.tutorial : undefined;
  const tutorials = main ? [main, ...(exercise.more_tutorials ?? [])] : [];

  const play = async (video: Tutorial) => {
    if (navigator.onLine === false) return setPlayer({ video, error: "Parece que no hay conexión a internet." });
    setBusy(true);
    try {
      setPlayer({ video, url: await api.getTutorialUrl(exercise.id, video.youtube_id) });
    } catch (e) {
      setPlayer({ video, error: errorMessage(e) });
    }
    setBusy(false);
  };
  const openBrowser = (video: Tutorial) =>
    api.openTutorialInBrowser(exercise.id, video.youtube_id).catch((e) => setPlayer({ video, error: errorMessage(e) }));

  const url = player && "url" in player ? player.url : undefined;
  return (
    <div className="stage">
      {url ? (
        <iframe
          className="player"
          src={url}
          title={`Tutorial: ${exercise.name.es}`}
          sandbox="allow-scripts allow-same-origin allow-presentation"
          allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
          allowFullScreen
        />
      ) : (
        <ExerciseMotion exercise={exercise} />
      )}
      {main &&
        (player ? (
          <div className="stage-foot">
            {"error" in player ? <p role="alert">{player.error}</p> : <p>¿No se ve el vídeo?</p>}
            <button type="button" className="btn btn-outline" onClick={() => void openBrowser(player.video)}>
              Abrir en el navegador
            </button>
            <button type="button" className="btn btn-outline" onClick={() => setPlayer(undefined)}>
              {url ? "Cerrar el vídeo" : "Volver"}
            </button>
          </div>
        ) : tutorials.length > 1 ? (
          <div className="stage-foot stage-videos">
            <b id="tutorials">Ver tutorial</b>
            <ul aria-labelledby="tutorials">
              {tutorials.map((t) => (
                <li key={t.youtube_id}>
                  <button type="button" disabled={busy} onClick={() => void play(t)}>
                    <b>{t.title}</b>
                    <small>{t.channel}</small>
                  </button>
                </li>
              ))}
            </ul>
            <small>Vídeos de YouTube, que recibirá tu dirección IP.</small>
          </div>
        ) : (
          <div className="stage-foot">
            <button type="button" className="btn btn-on" disabled={busy} onClick={() => void play(main)}>
              Ver tutorial
            </button>
            <p>
              {main.title}
              <br />
              <small>Vídeo de {main.channel} en YouTube, que recibirá tu dirección IP.</small>
            </p>
          </div>
        ))}
    </div>
  );
}
