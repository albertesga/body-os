// Where each part of the app lives: today and the week, common to every module, the screens of
// Cuerpo, the ones of Comida, the ones of Aprender and Settings. Every link between screens goes through this module,
// so nothing points to a screen that no longer exists.
import type { LibraryTab } from "../features/learn/LibraryScreen";
import type { Destination } from "../ipc/bindings/Destination";

export type Screen = "week" | "today" | "plan" | "exercises" | "goals" | "progress" | "matches" | "recipes" | "shopping" | "nutrition" | "path" | "practice" | "cards" | "learning" | "settings";
export type ProgressView = "summary" | "body" | "history" | "assessment" | "reports" | "recommendations";
export type SettingsSection = "calendar" | "credits" | "imports" | "food" | "learn";

export type Route =
  /** `monday`: week to open. `prepare`: step by step. */
  | { screen: "week"; monday?: string; prepare?: boolean }
  | { screen: "today" }
  | { screen: "plan" }
  | { screen: "exercises"; muscle?: string | null }
  | { screen: "goals"; goalId?: number | null }
  | {
      screen: "progress";
      view: ProgressView;
      highlightId?: string | null;
      workoutId?: number | null;
      historyTab?: "records" | "progress";
      metricId?: string | null;
    }
  | { screen: "matches" }
  | { screen: "recipes" }
  | { screen: "shopping" }
  | { screen: "nutrition" }
  | { screen: "path" }
  | { screen: "practice" }
  | { screen: "cards"; tab?: LibraryTab }
  | { screen: "learning" }
  | { screen: "settings"; section?: SettingsSection };

/** What a menu entry opens. */
export function routeOf(screen: Screen): Route {
  return screen === "progress" ? { screen, view: "summary" } : { screen };
}

/** Screen where the user can act on a recommendation. It never changes anything by itself. */
export function routeForDestination(to: Destination, targetId: string | null): Route {
  switch (to) {
    case "plan":
      return { screen: "plan" };
    case "library":
      return { screen: "exercises" };
    case "goal":
      return { screen: "goals", goalId: targetId === null ? null : Number(targetId) };
    case "assessment":
      return { screen: "progress", view: "assessment", metricId: targetId };
    case "history":
      return { screen: "progress", view: "history", historyTab: targetId ? "progress" : "records" };
  }
}
