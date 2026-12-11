// Execution images bundled with the app (data/exercises/media). Vite copies each file
// into the build and gives back a same-origin URL, so nothing is loaded from the network.
import type { ExerciseMedia } from "../../ipc/bindings/ExerciseMedia";
import type { MediaRole } from "../../ipc/bindings/MediaRole";

const FILES = import.meta.glob("../../../data/exercises/media/*/*.webp", {
  eager: true,
  query: "?url",
  import: "default",
}) as Record<string, string>;

const PREFIX = "../../../data/exercises/media/";

const URLS = new Map(Object.entries(FILES).map(([path, url]) => [path.slice(PREFIX.length), url]));

/** URL of a catalog image, or undefined if the file is not bundled. */
export function mediaUrl(file: string): string | undefined {
  return URLS.get(file);
}

export const ROLE_LABELS: Record<MediaRole, string> = {
  start: "Posición inicial",
  end: "Posición final",
  single: "Ejecución",
};

/** Short credit line: "Everkinetic · CC BY-SA 4.0", or "Bryl Lim (Workout Guide) · …". */
export function shortCredit(m: ExerciseMedia): string {
  const c = m.credit;
  const who = c.creator === c.source_name || c.source_name.startsWith(c.creator) ? c.creator : `${c.creator} (${c.source_name})`;
  return `${who} · ${c.license}`;
}
