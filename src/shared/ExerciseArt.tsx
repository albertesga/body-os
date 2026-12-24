// The picture of an exercise, used wherever one is named: its two positions as line art in
// the zone's text colour, cross-fading. Without a licensed illustration, the name on the
// zone colour takes its place. With reduced motion both positions stay side by side (CSS).
import type { Exercise } from "../ipc/bindings/Exercise";
import { mediaUrl } from "../features/exercises/media";

type Drawable = Pick<Exercise, "name" | "media">;

/** Start and end image URLs, or the single one. */
export function artUrls(e: Drawable): string[] {
  const media = e.media ?? [];
  const order = ["start", "single", "end"] as const;
  return order.flatMap((role) => media.filter((m) => m.role === role).slice(0, 1)).flatMap((m) => mediaUrl(m.file) ?? []);
}

/** `moving` alternates the positions; still pictures show only the first one. `decorative`
 * when the name is written next to it, so screen readers do not hear it twice. */
export function ExerciseArt(props: { exercise: Drawable; moving?: boolean; decorative?: boolean; className?: string }) {
  const urls = artUrls(props.exercise);
  const cls = `art${props.className ? ` ${props.className}` : ""}`;
  if (urls.length === 0)
    return (
      <span className={`${cls} art-name`} aria-hidden="true">
        {props.exercise.name.es}
      </span>
    );
  const moving = Boolean(props.moving) && urls.length > 1;
  return (
    <span className={cls} data-moving={moving || undefined} {...(props.decorative ? { "aria-hidden": true } : { role: "img", "aria-label": `Ilustración: ${props.exercise.name.es}` })}>
      {(moving ? urls : urls.slice(0, 1)).map((url) => (
        <span key={url} className="art-frame" style={{ maskImage: `url("${url}")`, WebkitMaskImage: `url("${url}")` }} />
      ))}
    </span>
  );
}
