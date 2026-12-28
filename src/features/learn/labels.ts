// Words and colours of the learning module, in one place.
import type { DocumentaryKind } from "../../ipc/bindings/learn/DocumentaryKind";
import type { KnowledgeStatus } from "../../ipc/bindings/learn/KnowledgeStatus";
import { durationText } from "../../shared/dates";

/** Domains that come with the app, each with its colour. */
const BUILTIN = ["english", "history", "rhetoric", "humor", "core-economics", "core-science", "core-philosophy", "core-music-production"];
/** Domains learnt by doing: their sessions are workshops, always of an hour. */
const WORKSHOPS = ["core-music-production"];
export const WORKSHOP_MINUTES = 60;
export const isWorkshop = (id: string | null | undefined): id is string => !!id && WORKSHOPS.includes(id);
/** Longest planned session of a domain, from the one of the profile. */
export const longestFor = (id: string | null | undefined, max: number) => (isWorkshop(id) ? Math.max(max, WORKSHOP_MINUTES) : max);
/** Value of `data-domain`: the user's own domains share one colour. */
export const domainLook = (id: string | null) => (id && BUILTIN.includes(id) ? id : id ? "own" : "study");

/** The part of the title of a topic that fits in a poster: "Supervivencia: saludar, pedir…",
 * "Primeras civilizaciones · Egipto". */
export const topicWord = (title: string) => title.split(" · ").at(-1)!.split(":")[0]!;

/** Language of the cards of a domain, for screen readers and the spelling of the browser. */
export const cardLang = (domainId: string) => (domainId === "english" ? "en" : undefined);

export const LEVELS = ["A1", "A2", "B1", "B2", "C1"];
export const DAILY_MINUTES = [5, 10, 15, 20, 30];
/** Longest study session of the week: a guided one lasts an hour at most. */
export const SESSION_MAX = [20, 30, 45, 60];
/** Part of the day where the week looks first for room. */
export const TIME_SLOTS = [
  { id: null, label: "Me da igual" },
  { id: "morning", label: "Por la mañana" },
  { id: "midday", label: "A mediodía" },
  { id: "afternoon", label: "Por la tarde" },
  { id: "night", label: "Por la noche" },
];
export const WEEKDAYS = [
  { short: "lun", label: "Lunes" },
  { short: "mar", label: "Martes" },
  { short: "mié", label: "Miércoles" },
  { short: "jue", label: "Jueves" },
  { short: "vie", label: "Viernes" },
  { short: "sáb", label: "Sábado" },
  { short: "dom", label: "Domingo" },
];

/** What the user knows of a card. It always comes from the answers. */
export const STATUS: Record<KnowledgeStatus, string> = {
  captured: "Sin estudiar",
  needs_organization: "Sin estudiar",
  understanding: "Empezada",
  practiced: "La reconoces",
  retrieved: "La recuerdas",
  applied: "La has usado",
  consolidating: "Casi consolidada",
  consolidated: "Consolidada",
};
/** Groups of statuses of the library filter. */
export const STATUS_FILTERS: { id: string; label: string; statuses: KnowledgeStatus[] }[] = [
  { id: "new", label: "Sin estudiar", statuses: ["captured", "needs_organization"] },
  { id: "started", label: "Empezadas", statuses: ["understanding", "practiced"] },
  { id: "known", label: "Las recuerdas", statuses: ["retrieved", "applied", "consolidating", "consolidated"] },
];

export const DOCUMENTARY: Record<DocumentaryKind, string> = { documentary: "documental", lecture: "conferencia", talk: "charla", lesson: "lección" };
export const LANGUAGES: Record<string, string> = { es: "en español", ca: "en catalán", en: "en inglés" };

/** Inside a sentence, keeping names and initials as they are. */
export const lowerFirst = (t: string) => t.charAt(0).toLowerCase() + t.slice(1);
export const countOf = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
export const cardsText = (n: number) => countOf(n, "tarjeta", "tarjetas");

/** "6 repasos y 3 tarjetas nuevas". */
export function sizeText(size: { reviews: number; newCards: number } | undefined): string {
  if (!size) return "";
  return [size.reviews > 0 && countOf(size.reviews, "repaso", "repasos"), size.newCards > 0 && countOf(size.newCards, "tarjeta nueva", "tarjetas nuevas")].filter(Boolean).join(" y ");
}

/** "hoy", "mañana", "en 3 días"… from now to an instant, by local days. */
export function whenLabel(iso: string, now = new Date()): string {
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(new Date(iso)) - day(now)) / 86_400_000);
  if (days <= 0) return "hoy";
  if (days === 1) return "mañana";
  if (days < 45) return `en ${days} días`;
  return `en ${Math.round(days / 30)} meses`;
}

/** "24 de diciembre de 2026" from an ISO instant or day. */
export const longDate = (iso: string) => new Date(iso.length === 10 ? `${iso}T12:00:00` : iso).toLocaleDateString("es-ES", { day: "numeric", month: "long", year: "numeric" });

/** Length of a film, or of each episode of a series. */
export function lengthText(d: { minutes: number | null; episodes: number | null }): string {
  const minutes = d.minutes ? durationText(d.minutes) : "";
  if (d.episodes && d.episodes > 1) return minutes ? `${d.episodes} episodios de ${minutes}` : `${d.episodes} episodios`;
  return minutes;
}
