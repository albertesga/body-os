// Words of the food tools: foods, dishes, tastes, log and reports.
import type { DishPriority } from "../../ipc/bindings/food/DishPriority";
import type { ExclusionKind } from "../../ipc/bindings/food/ExclusionKind";
import type { FoodCost } from "../../ipc/bindings/food/FoodCost";
import type { FoodMetric } from "../../ipc/bindings/food/FoodMetric";
import type { FoodOriginKind } from "../../ipc/bindings/food/FoodOriginKind";
import type { FoodSum } from "../../ipc/bindings/food/FoodSum";
import type { FoodUnit } from "../../ipc/bindings/food/FoodUnit";
import type { PreferenceLevel } from "../../ipc/bindings/food/PreferenceLevel";
import type { PreparationState } from "../../ipc/bindings/food/PreparationState";
import type { PrepMethod } from "../../ipc/bindings/food/PrepMethod";
import type { Storage } from "../../ipc/bindings/food/Storage";
import type { TargetMetric } from "../../ipc/bindings/food/TargetMetric";
import { roundText } from "./labels";

export const STATES: Record<PreparationState, string> = {
  unspecified: "Sin indicar",
  raw: "Crudo",
  cooked: "Cocinado",
  boiled: "Hervido",
  grilled: "A la plancha",
  roasted: "Asado",
  fried: "Frito",
  drained: "Escurrido",
  frozen: "Congelado",
  dried: "Seco",
  as_sold: "Como se vende",
};

export const METHODS: Record<PrepMethod, string> = {
  boiled: "Hervir",
  roasted: "Asar",
  grilled: "A la plancha",
  fried: "Freír",
  cooked: "Cocinar",
  sauce: "Para la salsa:",
  unspecified: "Preparar",
};

export const PLACES: Record<Storage, string> = { fridge: "Nevera", freezer: "Congelador", pantry: "Despensa", other: "Otro sitio" };

export const LEVELS: Record<PreferenceLevel, string> = {
  love: "Me encanta",
  like: "Me gusta",
  neutral: "Me da igual",
  dislike: "No me gusta",
  exclude: "No lo como",
};
/** What a taste can be. Not eating something is an exclusion, with its reason. */
export const TASTES: PreferenceLevel[] = ["love", "like", "neutral", "dislike"];

export const EXCLUSIONS: Record<ExclusionKind, string> = {
  medical: "Por salud",
  religious_ethical: "Por religión o ética",
  personal: "Porque no quiero",
  temporary: "Hasta una fecha",
};

export const PRIORITIES: Record<DishPriority, string> = {
  balanced: "Que encaje con mi objetivo",
  high_protein: "Más proteína",
  high_fiber: "Más fibra",
  cheap: "Gastar poco",
  few_ingredients: "Pocos ingredientes",
  at_home: "Usar lo que tengo en casa",
};

export const METRICS: Record<FoodMetric, { label: string; unit: string }> = {
  energy: { label: "Energía", unit: "kcal" },
  protein: { label: "Proteína", unit: "g" },
  carbs: { label: "Hidratos", unit: "g" },
  fat: { label: "Grasa", unit: "g" },
  fiber: { label: "Fibra", unit: "g" },
  vegetables: { label: "Verdura", unit: "g" },
  fruit: { label: "Fruta", unit: "g" },
};
export const GAPS: Record<TargetMetric, FoodMetric> = {
  energy_kcal: "energy",
  protein_g: "protein",
  carbohydrate_g: "carbs",
  fat_g: "fat",
  fiber_g: "fiber",
  vegetables_g: "vegetables",
  fruit_g: "fruit",
};

export const FROM: Record<FoodOriginKind, string> = { included: "De la app", own: "Tuyo", imported: "Importado" };

const fine = new Intl.NumberFormat("es-ES", { maximumFractionDigits: 2 });
export const fineText = (n: number) => fine.format(n);
const cents = new Intl.NumberFormat("es-ES", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
/** The currency is what the user wrote or chose: a symbol or a code. */
export const moneyText = (n: number, currency: string) => `${cents.format(n)} ${currency}`;

/** A sum with foods without the value says that it is higher. */
export const sumText = (s: FoodSum, unit: string) => (s.value === null ? "sin datos" : `${s.missing.length > 0 ? "al menos " : ""}${roundText(s.value)} ${unit}`);
export const per100 = (unit: FoodUnit) => `por 100 ${unit}`;

/** What it costs, or why there is no figure. */
export function costText(c: FoodCost): string {
  if (c.mixed_currency) return "precios en monedas distintas";
  if (c.value === null || c.currency === null) return "sin precios";
  const missing = c.total - c.priced;
  const money = moneyText(c.value, c.currency);
  return missing === 0 ? money : `al menos ${money}, ${missing === 1 ? "falta 1 precio" : `faltan ${missing} precios`}`;
}

/** "24/12/2026" from a civil date or an instant, in the zone of the user. */
export const shortDate = (s: string) => new Date(s.length === 10 ? `${s}T12:00:00` : s).toLocaleDateString("es-ES", { day: "numeric", month: "long", year: "numeric" });

export const countText = (n: number, one: string, many: string) => `${roundText(n)} ${n === 1 ? one : many}`;
/** "una, dos y tres". */
export const listText = (all: string[]) => new Intl.ListFormat("es-ES", { type: "conjunction" }).format(all);
