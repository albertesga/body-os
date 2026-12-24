// The dish, large: its photo, or the video of the technique when the recipe has one, with
// the credit of what is on screen.
import { useState } from "react";
import type { RecipeView } from "../../ipc/bindings/RecipeView";
import { DishPhoto } from "./DishPhoto";
import { posterUrl, videoUrl } from "./media";

export function DishStage(props: { recipe: Pick<RecipeView, "name" | "photo" | "video">; onOpenCredits?: () => void }) {
  const { name, photo, video } = props.recipe;
  const [playing, setPlaying] = useState(false);
  const [failed, setFailed] = useState(false);
  const media = playing ? video : photo;
  return (
    <div className="stage dish-stage" data-module="food">
      {playing && video ? (
        <video src={videoUrl(video.file)} poster={posterUrl(video.file)} aria-label={`Vídeo: ${video.title}`} autoPlay controls muted loop playsInline onError={() => (setFailed(true), setPlaying(false))} />
      ) : (
        <DishPhoto file={photo?.file} name={name} eager />
      )}
      {(media || video) && (
        <div className="stage-foot">
          {video && !failed && (
            <button type="button" className="btn btn-on" onClick={() => setPlaying(!playing)}>
              {playing ? "Ver la foto" : "Ver la técnica en vídeo"}
            </button>
          )}
          {failed && <p role="alert">No se ha podido reproducir el vídeo.</p>}
          {media && (
            <p className="small">
              {playing ? "Vídeo de una técnica parecida" : "Foto orientativa"}: {media.author}, {media.license}.{" "}
              {props.onOpenCredits && (
                <button type="button" className="link-text" onClick={props.onOpenCredits}>
                  Créditos
                </button>
              )}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
