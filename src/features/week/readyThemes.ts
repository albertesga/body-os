// Trabajo and Personal: themes offered from the first day, each with its colour. They are
// created with the first island that uses them, and from then on they are the user's.
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import type { ThemeColor } from "../../ipc/bindings/ThemeColor";
import { COLOR_IDS } from "./palette";

type ReadyTheme = { name: string; color: ThemeColor };
const READY: ReadyTheme[] = [
  { name: "Trabajo", color: "violet" },
  { name: "Personal", color: "brown" },
];

const sameName = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

/** The ones that do not exist yet. An archived one exists: the user took it away. If another
 * theme has its colour, it gets a free one, better if it is not the one of the other. */
export function readyThemes(themes: PlanTheme[]): ReadyTheme[] {
  const missing = READY.filter((r) => !themes.some((t) => sameName(t.name, r.name)));
  const taken = new Set(themes.map((t) => t.color));
  const own = new Set(missing.map((r) => r.color));
  return missing.map((r) => {
    const free = COLOR_IDS.filter((c) => !taken.has(c));
    const color = free.includes(r.color) ? r.color : (free.find((c) => !own.has(c)) ?? free[0] ?? r.color);
    taken.add(color);
    return { ...r, color };
  });
}

/** Colour suggested for a new theme: a free one, better if Trabajo and Personal do not need it. */
export function freeColor(themes: PlanTheme[]): ThemeColor {
  const free = COLOR_IDS.filter((c) => !themes.some((t) => t.color === c));
  const kept = readyThemes(themes).map((r) => r.color);
  return free.find((c) => !kept.includes(c)) ?? free[0] ?? "ink";
}

/** Colour with which a theme of that name is created. */
export const newThemeColor = (name: string, themes: PlanTheme[]): ThemeColor => readyThemes(themes).find((r) => sameName(r.name, name))?.color ?? freeColor(themes);
