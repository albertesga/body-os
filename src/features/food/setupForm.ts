// Answers of the setup and of Settings › Comida, while they are being typed.
import { useCallback } from "react";
import { api } from "../../ipc/api";
import type { ActivityLevel } from "../../ipc/bindings/ActivityLevel";
import type { Allergen } from "../../ipc/bindings/Allergen";
import type { CookingTime } from "../../ipc/bindings/CookingTime";
import type { DietaryPattern } from "../../ipc/bindings/DietaryPattern";
import type { FoodGoal } from "../../ipc/bindings/FoodGoal";
import type { FoodSettings } from "../../ipc/bindings/FoodSettings";
import type { FoodSetupInput } from "../../ipc/bindings/FoodSetupInput";
import type { FoodTarget } from "../../ipc/bindings/FoodTarget";
import type { MealTime } from "../../ipc/bindings/MealTime";
import { parseNumber } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";

export type SetupForm = {
  goal: FoodGoal | null;
  activity: ActivityLevel | null;
  /** As typed; `null` keeps the suggested amount. */
  kcal: string | null;
  protein: string | null;
  pattern: DietaryPattern;
  allergens: Allergen[];
  meals: MealTime[];
  cooking: CookingTime;
  repeat: boolean;
};

/** Meals a day the setup starts with. */
const USUAL_MEALS = 3;

export function emptySetup(schedules: MealTime[][]): SetupForm {
  return {
    goal: null,
    activity: null,
    kcal: null,
    protein: null,
    pattern: "omnivore",
    allergens: [],
    meals: schedules.find((s) => s.length === USUAL_MEALS) ?? schedules[0] ?? [],
    cooking: "from20_to40",
    repeat: true,
  };
}

export const setupFrom = (s: FoodSettings, target: FoodTarget | null): SetupForm => ({
  goal: s.goal,
  activity: s.activity_level,
  kcal: typed(target?.energy_kcal),
  protein: typed(target?.protein_g),
  pattern: s.pattern,
  allergens: s.allergens,
  meals: s.meals,
  cooking: s.cooking_time,
  repeat: s.repeat_meals,
});

/** An amount as it is typed. */
export const typed = (n: number | null | undefined) => (n == null ? null : String(Math.round(n)));

/** `null` when something is still missing. */
export function setupInput(f: SetupForm, energy_kcal: number | null, protein_g: number | null): FoodSetupInput | null {
  if (!f.goal || !f.activity || energy_kcal === null || protein_g === null) return null;
  return {
    goal: f.goal,
    activity_level: f.activity,
    energy_kcal,
    protein_g,
    pattern: f.pattern,
    allergens: f.allergens,
    meal_times: f.meals.map((m) => m.time),
    cooking_time: f.cooking,
    repeat_meals: f.repeat,
  };
}

/** The daily target for those answers. Amounts that are not a number are not asked for:
 * the last preview stays and nothing can be saved. */
export function useTarget(f: Pick<SetupForm, "goal" | "activity" | "kcal" | "protein">) {
  const [kcal, protein] = [f.kcal, f.protein].map((t) => (t === null ? null : (parseNumber(t) ?? undefined)));
  const { goal, activity } = f;
  const asked = [goal, activity, kcal, protein].join("|");
  const load = useCallback(async () => {
    if (!goal || !activity) return null;
    if (kcal === undefined || protein === undefined) throw { kind: "validation", field: null, message: "Escribe las dos cantidades con números." };
    return { asked, preview: await api.previewFoodTarget(goal, activity, kcal, protein) };
  }, [asked, goal, activity, kcal, protein]);
  const { data, error } = useLoad(load);
  // The amounts of a previous answer can be shown for a moment, never saved.
  const now = !error && data?.asked === asked ? data.preview : undefined;
  return {
    preview: data?.preview,
    error,
    energy: now?.energy_kcal ?? null,
    protein: now?.protein_g ?? null,
  };
}
export type Target = ReturnType<typeof useTarget>;
