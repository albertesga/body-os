// Words of the matches. Who won, and where each match goes, come from Rust.
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { MatchOutcome } from "../../ipc/bindings/MatchOutcome";
import type { PadelMatch } from "../../ipc/bindings/PadelMatch";
import { capitalize } from "../../shared/capitalize";
import { addDays, dayLabel, hourText, parseIso } from "../../shared/dates";

export const OUTCOMES: { id: MatchOutcome; label: string }[] = [
  { id: "won", label: "Ganado" },
  { id: "lost", label: "Perdido" },
  { id: "draw", label: "Empate" },
];
export const outcomeLabel = (o: MatchOutcome) => OUTCOMES.find((x) => x.id === o)?.label ?? "";

/** Padel of the plan, also under a longer name. Rust checks it again. */
export const isPadel = (a: Pick<CalendarEntry, "kind" | "title">) => a.kind === "sport" && /p[aá]del/i.test(a.title);

export const setsText = (m: Pick<PadelMatch, "result">) => (m.result?.sets ?? []).map((s) => `${s.own}-${s.theirs}`).join(" ");

/** "Contra Ana y Luis"; without opponents, just what it is. */
export const versusText = (m: Pick<PadelMatch, "opponents">) => (m.opponents ? `Contra ${m.opponents}` : "Partido de pádel");

/** "hoy", "mañana", "sábado 12 de diciembre", with the year when it is another one. */
export function matchDay(date: string, today: string): string {
  if (date === today) return "hoy";
  if (date === addDays(today, 1)) return "mañana";
  if (date === addDays(today, -1)) return "ayer";
  const d = parseIso(date);
  const month = d.toLocaleDateString("es-ES", { month: "long" });
  return `${dayLabel(date)} de ${month}${date.slice(0, 4) === today.slice(0, 4) ? "" : ` de ${d.getFullYear()}`}`;
}

export const whenPlayed = (m: Pick<PadelMatch, "date" | "start_min">, today: string) => [matchDay(m.date, today), m.start_min !== null && hourText(m.start_min)].filter(Boolean).join(", ");

/** What Hoy says of the match of today: opponents, hour and score, as far as they are known. */
export function matchSummary(m: PadelMatch): string {
  const who = [m.opponents && versusText(m), m.start_min !== null && `a las ${hourText(m.start_min)}`].filter(Boolean).join(", ");
  const score = m.result && [outcomeLabel(m.result.outcome), setsText(m)].filter(Boolean).join(", ");
  return [who, score].filter((t): t is string => !!t).map((t) => `${capitalize(t)}.`).join(" ");
}
