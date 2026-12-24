// Illustrations for things that are not an exercise (a goal, some equipment, a category of
// tests, an advice): a representative exercise of the library. Decorative: they never say
// that the exercise is the recommended one.
import type { EquipmentId } from "../ipc/bindings/EquipmentId";
import type { Exercise } from "../ipc/bindings/Exercise";
import type { GoalId } from "../ipc/bindings/GoalId";
import type { MetricCategory } from "../ipc/bindings/MetricCategory";
import { artUrls } from "./ExerciseArt";
import { zoneOf, type Zone } from "./zones";

export type ById = ReadonlyMap<string, Exercise>;
export type Visual = { exercise?: Exercise; zone: Zone };

/** First illustrated exercise of the list, else the first known one. */
export function pictureOf(ids: string[], byId: ById | undefined): Visual {
  const known = ids.flatMap((id) => byId?.get(id) ?? []);
  const exercise = known.find((e) => artUrls(e).length > 0) ?? known[0];
  return { exercise, zone: exercise ? zoneOf(exercise) : "core" };
}

export const GOAL_PICTURE: Record<GoalId, string> = {
  "health-longevity": "farmers-carry",
  strength: "barbell-back-squat",
  hypertrophy: "dumbbell-alternating-curl",
  power: "kettlebell-swing",
  speed: "broad-jump",
  "cardiorespiratory-endurance": "burpee",
  agility: "lateral-bound",
  mobility: "worlds-greatest-stretch",
  calisthenics: "l-sit-hold",
  "body-control": "single-leg-squat",
};

export const EQUIPMENT_PICTURE: Record<EquipmentId, string> = {
  "full-gym": "barbell-bench-press",
  dumbbell: "dumbbell-lateral-raise",
  barbell: "conventional-deadlift",
  machine: "machine-chest-press",
  cable: "seated-cable-row",
  kettlebell: "kettlebell-swing",
  band: "band-pull-apart",
  "pull-up-bar": "chin-up",
  "dip-bars": "parallel-bar-dip",
  "medicine-ball": "russian-twist",
  "plyo-box": "box-jump",
  bodyweight: "push-up",
};

export const CATEGORY_PICTURE: Record<MetricCategory, string> = {
  "strength-endurance": "barbell-back-squat",
  "power-jumps": "box-jump",
  "speed-agility": "lateral-bound",
  cardio: "burpee",
  mobility: "worlds-greatest-stretch",
  "balance-coordination": "single-leg-squat",
  "body-composition": "bodyweight-squat",
  "skills-calisthenics": "l-sit-hold",
};

/** Tests that look like an exercise of the library, or need the same. The rest use the picture of their
 * category, except those at rest or walking (null): any exercise would mislead. */
export const METRIC_PICTURE: Record<string, string | null> = {
  "bench-press-e1rm": "barbell-bench-press",
  "leg-press-e1rm": "leg-press",
  "hip-thrust-e1rm": "barbell-hip-thrust",
  "pull-up-max-reps": "pull-up",
  "dip-max-reps": "parallel-bar-dip",
  "grip-strength": "farmers-carry",
  "dead-hang": "dead-hang",
  "front-plank": "front-plank",
  "side-plank": "side-plank",
  "sorensen-hold": "back-extension",
  "resting-heart-rate": null,
  "heart-rate-recovery": null,
  "six-minute-walk": null,
};

export function metricPicture(id: string, category: MetricCategory | undefined, byId: ById | undefined): Visual {
  const own = METRIC_PICTURE[id];
  const look = pictureOf([own ?? undefined, category && CATEGORY_PICTURE[category]].filter((x) => x !== undefined), byId);
  return own === null ? { zone: look.zone } : look;
}
