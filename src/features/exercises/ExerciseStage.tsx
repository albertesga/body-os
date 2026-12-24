// The big picture of the exercise sheet and of the guided session: the movement, and on
// demand the YouTube tutorial in its place. Nothing is requested from YouTube until "Ver
// tutorial"; the player lives in a page served by the app itself (see tutorials.rs).
import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { Exercise } from "../../ipc/bindings/Exercise";
import { ExerciseMotion } from "../../shared/ExerciseMotion";

type Player = { url: string } | { error: string };

/** Whether internet videos are on. Off while it is not known. */
function useOnlineVideos(): boolean {
  const [on, setOn] = useState(false);
  useEffect(() => {
    let live = true;
    api.getAppPreferences().then(
      (p) => live && setOn(p.online_videos),
      () => {},
    );
    return () => {
      live = false;
    };
  }, []);
  return on;
}

/** Give it the exercise id as `key`: another exercise starts without the player. */
export function ExerciseStage(props: { exercise: Exercise }) {
  const { exercise } = props;
  const online = useOnlineVideos();
  const [player, setPlayer] = useState<Player>();
  const [busy, setBusy] = useState(false);
  const tutorial = online ? exercise.tutorial : undefined;

  const play = async () => {
    if (navigator.onLine === false) return setPlayer({ error: "Parece que no hay conexión a internet." });
    setBusy(true);
    try {
      setPlayer({ url: await api.getTutorialUrl(exercise.id) });
    } catch (e) {
      setPlayer({ error: errorMessage(e) });
    }
    setBusy(false);
  };
  const openBrowser = () => api.openTutorialInBrowser(exercise.id).catch((e) => setPlayer({ error: errorMessage(e) }));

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
      {tutorial &&
        (player ? (
          <div className="stage-foot">
            {"error" in player ? <p role="alert">{player.error}</p> : <p>¿No se ve el vídeo?</p>}
            <button type="button" className="btn btn-outline" onClick={() => void openBrowser()}>
              Abrir en el navegador
            </button>
            <button type="button" className="btn btn-outline" onClick={() => setPlayer(undefined)}>
              {url ? "Cerrar el vídeo" : "Volver"}
            </button>
          </div>
        ) : (
          <div className="stage-foot">
            <button type="button" className="btn btn-on" disabled={busy} onClick={() => void play()}>
              Ver tutorial
            </button>
            <p>
              {tutorial.title}
              <br />
              <small>Vídeo de {tutorial.channel} en YouTube, que recibirá tu dirección IP.</small>
            </p>
          </div>
        ))}
    </div>
  );
}
