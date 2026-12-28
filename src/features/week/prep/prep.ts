// What the preparation of a week needs to know before anything is saved: which week, which
// steps and what can be repeated. The rules about what may be saved live in Rust.
import type { PlanIsland } from "../../../ipc/bindings/PlanIsland";
import type { PlanTheme } from "../../../ipc/bindings/PlanTheme";
import type { ThemeKey } from "../../../ipc/bindings/ThemeKey";
import type { WeekPlan } from "../../../ipc/bindings/WeekPlan";
import { addDays, weekStart } from "../../../shared/dates";

/** What has a fixed hour goes first; the proposals fill the gaps it leaves. */
export const STEPS = [
  { id: "repeat", label: "Repetir" },
  { id: "padel", label: "Pádel" },
  { id: "own", label: "Lo tuyo" },
  { id: "train", label: "Entrenos" },
  { id: "study", label: "Estudio" },
  { id: "meals", label: "Comidas" },
  { id: "review", label: "Repaso" },
] as const;
export type Step = (typeof STEPS)[number]["id"];

/** Where something new has gone. */
export type Added = { date: string; start_min: number };

const AFTERNOON = 15 * 60;
const isSunday = (date: string) => addDays(weekStart(date), 6) === date;

/** Week to prepare: the one on screen if it is still to come; on Sunday, the next one. */
export function prepWeek(today: string, shown: string): string {
  const current = weekStart(today);
  if (shown > current) return shown;
  return isSunday(today) ? addDays(current, 7) : current;
}

/** Week that Hoy offers to prepare: on Sunday afternoon and on Monday morning. */
export function prepDue(today: string, nowMin: number): string | null {
  if (isSunday(today) && nowMin >= AFTERNOON) return addDays(today, 1);
  if (weekStart(today) === today && nowMin < AFTERNOON) return today;
  return null;
}

/** Sessions of the week that wait for an hour. */
export const waitingStudy = (plan: WeekPlan) => plan.study.blocks.filter((b) => b.start_min === null && b.status === "pending");
export const withoutHour = (plan: WeekPlan) => plan.unplaced.length + waitingStudy(plan).length;
export const isEmptyWeek = (plan: WeekPlan) => plan.islands.length === 0 && plan.meals.length === 0 && !plan.study.blocks.some((b) => b.start_min !== null);

/** Own islands of last week as they would be in this one: the same ones that copying the
 * whole week would bring, without the days already gone. */
export function repeatable(last: PlanIsland[], plan: Pick<WeekPlan, "islands" | "themes">, today: string): PlanIsland[] {
  const active = new Set(plan.themes.filter((t) => !t.archived).map((t) => t.id));
  const same = (a: PlanIsland, b: PlanIsland) => !b.session && a.date === b.date && a.start_min === b.start_min && a.duration_min === b.duration_min && a.theme_id === b.theme_id && a.title === b.title;
  const out: PlanIsland[] = [];
  for (const i of last) {
    if (i.session || !active.has(i.theme_id)) continue;
    const moved = { ...i, date: addDays(i.date, 7), done: false };
    if (moved.date >= today && ![...plan.islands, ...out].some((x) => same(moved, x))) out.push(moved);
  }
  return out;
}

/** `theme`: one that the app brings, or the name of one of the user. */
export type Suggestion = { name: string; theme: { key: ThemeKey } | { name: string } };
const SUGGESTIONS: Suggestion[] = [
  { name: "Trabajo", theme: { name: "Trabajo" } },
  { name: "Personal", theme: { name: "Personal" } },
  { name: "Música", theme: { name: "Música" } },
  { name: "Lectura", theme: { key: "learn" } },
  { name: "Rutina de mañana", theme: { name: "Rutinas" } },
  { name: "Familia", theme: { key: "family" } },
  { name: "Amigos", theme: { name: "Ocio" } },
  { name: "Casa", theme: { name: "Casa" } },
];

/** Who already learns to make music has it in the step of the study. */
export const suggestionsFor = (music: boolean) => (music ? SUGGESTIONS.filter((s) => s.name !== "Música") : SUGGESTIONS);

/** Theme of a suggestion: its id, or the name of the one to create. `undefined` when it exists
 * but it is archived: the user took it away, so nothing is brought back. */
export function suggestedTheme(s: Suggestion, themes: PlanTheme[]): number | string | undefined {
  const { theme } = s;
  const found = themes.find((t) => ("key" in theme ? t.key === theme.key : t.name.toLowerCase() === theme.name.toLowerCase()));
  if (found) return found.archived ? undefined : found.id;
  return "name" in theme ? theme.name : undefined;
}
