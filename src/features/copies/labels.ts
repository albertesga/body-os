import type { CopyMedia } from "../../ipc/bindings/CopyMedia";
import type { CopyPart } from "../../ipc/bindings/CopyPart";
import { formatBytes } from "../../shared/units";

export const PARTS: Record<CopyPart, string> = { body: "Cuerpo y la Semana", food: "Comida", learn: "Aprender" };
const ALL = Object.keys(PARTS) as CopyPart[];

const and = (all: string[]) => new Intl.ListFormat("es-ES", { type: "conjunction" }).format(all);
export const partsText = (parts: CopyPart[]) => and(ALL.filter((p) => parts.includes(p)).map((p) => PARTS[p]));
export const missingFrom = (parts: CopyPart[]) => ALL.filter((p) => !parts.includes(p));

/** What a copy has, for the user to know it before going back to it. */
export function contentsText(parts: CopyPart[], media: CopyMedia): string {
  const many = media.files === 1 ? "1 foto o vídeo de tus intentos" : `${media.files} fotos y vídeos de tus intentos`;
  const pictures = media.files === 0 ? [] : [`${many} (${formatBytes(media.bytes)})`];
  return and([...ALL.filter((p) => parts.includes(p)).map((p) => PARTS[p]), ...pictures]);
}
