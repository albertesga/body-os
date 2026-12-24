// How the activities without a routine look on the week: a drawing of the catalog and the
// colour of the tile. Presentation only.
import type { EntryKind } from "../../ipc/bindings/EntryKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import { artUrls } from "../../shared/ExerciseArt";
import { zoneOf } from "../../shared/zones";

/** What goes on a day: the same for one date and for every week. */
export type Activity = { kind: EntryKind; routine_id: number | null; title: string | null; duration_s: number | null };

export const PADEL: Activity = { kind: "sport", routine_id: null, title: "Pádel", duration_s: 5400 };
export const CARDIO: Activity = { kind: "cardio", routine_id: null, title: "Cardio", duration_s: 1800 };
export const DAY_OFF: Activity = { kind: "rest", routine_id: null, title: "Día libre", duration_s: null };

export type Look = { art?: Exercise; zone?: string };
type ById = ReadonlyMap<string, Exercise>;

/** First exercise with a drawing, and the zone of the first one. */
export function routineLook(items: readonly Pick<RoutineItem, "exercise_id">[], byId: ById): Look {
  const known = items.flatMap((i) => byId.get(i.exercise_id) ?? []);
  const art = known.find((e) => artUrls(e).length > 0) ?? known[0];
  return { art, zone: art && zoneOf(art) };
}

export function activityLook(a: Pick<Activity, "kind" | "title">, byId: ById): Look {
  if (a.kind === "sport") return { art: /p[aá]del|tenis/i.test(a.title ?? "") ? byId.get("split-step") : undefined, zone: "sport" };
  if (a.kind === "cardio") return { art: byId.get("jump-rope"), zone: "sport" };
  if (a.kind === "mobility") return { art: byId.get("worlds-greatest-stretch"), zone: "mobility" };
  return {};
}
