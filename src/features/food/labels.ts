// Words and figures of the food module.
import type { ActivityLevel } from "../../ipc/bindings/ActivityLevel";
import type { Allergen } from "../../ipc/bindings/Allergen";
import type { CookingTime } from "../../ipc/bindings/CookingTime";
import type { DietaryPattern } from "../../ipc/bindings/DietaryPattern";
import type { FoodGoal } from "../../ipc/bindings/FoodGoal";
import type { FoodOrigin } from "../../ipc/bindings/FoodOrigin";
import type { MealWeekResult } from "../../ipc/bindings/MealWeekResult";
import type { PlannedMeal } from "../../ipc/bindings/PlannedMeal";
import type { RecipeKind } from "../../ipc/bindings/RecipeKind";
import type { ShoppingGroup } from "../../ipc/bindings/ShoppingGroup";

type Option = { label: string; hint: string };

export const GOALS: Record<FoodGoal, Option> = {
  fat_loss: { label: "Perder grasa", hint: "Un poco menos de energía al día" },
  weight_maintenance: { label: "Mantenerme", hint: "Comer bien sin cambiar de peso" },
  muscle_gain: { label: "Ganar músculo", hint: "Algo más de energía, para entrenar" },
  meal_organization: { label: "Organizarme mejor", hint: "Saber qué como y dejar de improvisar" },
  athletic_performance: { label: "Rendir en mi deporte", hint: "Energía para entrenar y competir" },
  general_health: { label: "Salud general", hint: "Comer bien en el día a día" },
  nutritional_quality: { label: "Comer más variado", hint: "Más alimentos frescos" },
  dietary_consistency: { label: "Más constancia", hint: "Horarios y hábitos regulares" },
};
/** The ones the setup offers. The rest only come from the data of Food OS. */
export const MAIN_GOALS: FoodGoal[] = ["fat_loss", "weight_maintenance", "muscle_gain", "meal_organization"];

export const ACTIVITY: Record<ActivityLevel, Option> = {
  sedentary_light: { label: "Poco", hint: "Trabajo sentado y poco más" },
  active_moderate: { label: "Bastante", hint: "De pie, andando o una hora de ejercicio al día" },
  vigorous: { label: "Muchísimo", hint: "Trabajo físico o mucho deporte" },
};

export const PATTERNS: Record<DietaryPattern, string> = {
  omnivore: "De todo",
  pescatarian: "Pescado, sin carne",
  vegetarian: "Vegetariano",
  vegan: "Vegano",
  other: "Otra forma de comer",
};
export const MAIN_PATTERNS: DietaryPattern[] = ["omnivore", "pescatarian", "vegetarian", "vegan"];

export const ALLERGENS: Record<Allergen, string> = {
  gluten_cereals: "Cereales con gluten",
  milk: "Leche y lactosa",
  eggs: "Huevo",
  fish: "Pescado",
  crustaceans: "Crustáceos",
  molluscs: "Moluscos",
  tree_nuts: "Frutos de cáscara",
  peanuts: "Cacahuetes",
  soybeans: "Soja",
  sesame: "Sésamo",
  celery: "Apio",
  mustard: "Mostaza",
  sulphites: "Sulfitos",
  lupin: "Altramuces",
};

export const COOKING_TIMES: Record<CookingTime, string> = {
  no_cooking: "Sin cocinar",
  under10: "10 min",
  from10_to20: "20 min",
  from20_to40: "40 min",
  over40: "Sin prisa",
};
export const MAIN_TIMES: CookingTime[] = ["under10", "from10_to20", "from20_to40", "over40"];

export const ORIGINS: Record<FoodOrigin, string> = {
  plant: "Vegetal",
  dairy: "Lácteo",
  egg: "Huevo",
  fish_seafood: "Pescado o marisco",
  meat: "Carne",
  other_animal: "Otro origen animal",
};

export const SHOP_GROUPS: Record<ShoppingGroup, string> = {
  vegetables: "Verdura",
  fruit: "Fruta",
  meat_poultry: "Carne",
  fish_seafood: "Pescado",
  dairy: "Lácteos y huevos",
  grains: "Pan, arroz y pasta",
  legumes: "Legumbres",
  oils_fats: "Aceites",
  other: "Otras cosas",
};
export const SHOP_ORDER = Object.keys(SHOP_GROUPS) as ShoppingGroup[];

/** Kinds of recipe of each moment of the day. */
export const MOMENTS: { id: string; label: string; kinds: RecipeKind[] }[] = [
  { id: "breakfast", label: "Desayuno", kinds: ["breakfast"] },
  { id: "main", label: "Comida y cena", kinds: ["bowl", "salad", "warm_plate", "spoon", "wrap"] },
  { id: "snack", label: "Merienda", kinds: ["snack"] },
];

/** Keys of a table in its order, with the current value too when it is not one of the usual. */
export const withCurrent = <T,>(usual: T[], current: T | null): T[] => (current === null || usual.includes(current) ? usual : [...usual, current]);

const whole = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 0, useGrouping: "always" } as unknown as Intl.NumberFormatOptions);
const fine = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 1 });
const parts = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 2 });

export const roundText = (n: number) => whole.format(n);
/** A missing value is not a zero. */
export const kcalText = (n: number | null) => (n === null ? "energía sin datos" : `${whole.format(n)} kcal`);
export const proteinText = (n: number | null) => (n === null ? "proteína sin datos" : `${whole.format(n)} g de proteína`);
export const servingsText = (n: number) => `${parts.format(n)} ${n === 1 ? "ración" : "raciones"}`;
/** "150 g", "7,5 g"; nothing after the number for loose units. */
export const amountText = (n: number, unit: string) => `${(n >= 10 ? whole : fine).format(n)}${unit ? ` ${unit}` : ""}`;

/** The name of a dish inside a sentence. */
export const dishInText = (name: string) => name.charAt(0).toLowerCase() + name.slice(1);

/** For searches: no accents, no capitals. */
export const plain = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();

const meals = (n: number) => `${n} ${n === 1 ? "comida" : "comidas"}`;

/** What filling the week did, in one line. */
export function filledText(r: MealWeekResult): string {
  if (r.created === 0) return r.empty > 0 ? "Ninguna receta encaja con lo que comes. Revisa tus ingredientes en Recetas." : "No queda ningún hueco por llenar.";
  const done = r.replaced > 0 ? `${meals(r.created)} con otra propuesta` : `${meals(r.created)} en tu semana`;
  return r.empty > 0 ? `${done}. ${r.empty === 1 ? "Queda 1 hueco" : `Quedan ${r.empty} huecos`} sin receta que encaje.` : done;
}

/** Why a planned meal needs a look: what the user does not eat goes first. */
export function mealWarning(m: PlannedMeal): string | undefined {
  if (m.blocked_foods.length > 0) return `Lleva ${m.blocked_foods.join(", ")}, que no encaja con lo que comes. Cámbiala por otra.`;
  const n = m.unconfirmed_foods.length;
  if (n === 0) return undefined;
  const names = m.unconfirmed_foods.slice(0, 3).join(", ");
  return `Falta confirmar los alérgenos de ${names}${n > 3 ? ` y ${n - 3} más` : ""}. Puedes hacerlo en Recetas.`;
}
