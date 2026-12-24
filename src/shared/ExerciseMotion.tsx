// The movement of an exercise, large: its looping clip when the app has one, the drawing
// otherwise. The clip never sounds, can be stopped, and waits for a tap when the system asks
// for less motion.
import { useRef, useState } from "react";
import type { Exercise } from "../ipc/bindings/Exercise";
import { clipUrl } from "../features/exercises/media";
import { ExerciseArt } from "./ExerciseArt";

export function ExerciseMotion(props: { exercise: Pick<Exercise, "name" | "media" | "clip"> }) {
  const { clip, name } = props.exercise;
  const video = useRef<HTMLVideoElement>(null);
  const [failed, setFailed] = useState<string>();
  const [playing, setPlaying] = useState(false);
  const [still] = useState(() => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false);
  if (!clip || failed === clip.file) return <ExerciseArt exercise={props.exercise} moving />;
  const toggle = () => {
    const v = video.current;
    if (!v) return;
    // Stopping it before it starts rejects with AbortError, and that is not a failure.
    if (v.paused) v.play().catch((e: DOMException) => e.name !== "AbortError" && setFailed(clip.file));
    else v.pause();
  };
  return (
    <div className="clip">
      <video
        ref={video}
        src={clipUrl(clip.file)}
        aria-label={`Vídeo: ${name.es}`}
        autoPlay={!still}
        muted
        loop
        playsInline
        onPlay={() => setPlaying(true)}
        onPause={() => setPlaying(false)}
        onError={() => setFailed(clip.file)}
      />
      <button type="button" className="clip-toggle" aria-label={playing ? "Parar el movimiento" : "Ver el movimiento"} onClick={toggle}>
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d={playing ? "M7 5h4v14H7zM13 5h4v14h-4z" : "M8 5v14l11-7z"} />
        </svg>
      </button>
    </div>
  );
}
