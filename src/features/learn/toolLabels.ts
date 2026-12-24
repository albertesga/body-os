// Words of the tools of Aprender, next to the everyday ones of `labels.ts`.
import type { AttachmentKind } from "../../ipc/bindings/learn/AttachmentKind";
import type { CaptureKind } from "../../ipc/bindings/learn/CaptureKind";
import type { SourceKind } from "../../ipc/bindings/learn/SourceKind";
import type { VideoKind } from "../../ipc/bindings/learn/VideoKind";
import type { VideoNoteKind } from "../../ipc/bindings/learn/VideoNoteKind";

export const CAPTURE: Record<CaptureKind, string> = {
  text: "Texto",
  vocabulary: "Palabra o expresión",
  idea: "Idea",
  historical_event: "Hecho histórico",
  quote: "Cita",
  rhetorical_technique: "Recurso retórico",
  humor_observation: "Observación de humor",
  question: "Pregunta",
  url: "Enlace",
  book_reference: "Libro",
  video_reference: "Vídeo",
  personal_experience: "Algo que te pasó",
};

export const SOURCE: Record<SourceKind, string> = {
  book: "Libro",
  video: "Vídeo",
  article: "Artículo",
  website: "Web",
  podcast: "Pódcast",
  course: "Curso",
  conversation: "Conversación",
  personal: "Experiencia propia",
  other: "Otra",
};

export const VIDEO: Record<VideoKind, string> = {
  youtube: "Vídeo de YouTube",
  documentary: "Documental",
  lecture: "Conferencia o clase",
  talk: "Charla",
  interview: "Entrevista",
  other: "Otro",
};

export const NOTE: Record<VideoNoteKind, string> = { note: "Nota", question: "Pregunta", concept: "Idea", verify: "Por comprobar" };

export const TEXT_KIND: Record<AttachmentKind, string> = { transcript: "Transcripción", notes: "Notas", outline: "Índice", other: "Otro texto" };

export const optionsOf = <T extends string>(labels: Record<T, string>) => (Object.keys(labels) as T[]).map((id) => ({ id, label: labels[id] }));

/** "1:02:03" or "4:05", as the marks of a video are written. */
export function clock(seconds: number): string {
  const s = Math.max(0, Math.round(seconds));
  const [h, m, rest] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60), String(s % 60).padStart(2, "0")];
  return h > 0 ? `${h}:${String(m).padStart(2, "0")}:${rest}` : `${m}:${rest}`;
}
