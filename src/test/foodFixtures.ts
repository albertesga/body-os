// In-memory fake of the food commands: real recipes of the catalogue with rounded amounts,
// and the Rust rules the screens depend on. The figures are only for the tests and the demo.
import ingredientsJson from "../../crates/food/resources/recipes/ingredients.json";
import photosJson from "../../crates/food/resources/recipes/photos.json";
import recipesJson from "../../crates/food/resources/recipes/recipes.json";
import videosJson from "../../crates/food/resources/recipes/videos.json";
import type { DayAmount } from "../ipc/bindings/DayAmount";
import type { FoodSetupInput } from "../ipc/bindings/FoodSetupInput";
import type { FoodState } from "../ipc/bindings/FoodState";
import type { FoodTargetPreview } from "../ipc/bindings/FoodTargetPreview";
import type { IngredientReview } from "../ipc/bindings/IngredientReview";
import type { IngredientReviewInput } from "../ipc/bindings/IngredientReviewInput";
import type { MealTime } from "../ipc/bindings/MealTime";
import type { NutritionWeek } from "../ipc/bindings/NutritionWeek";
import type { PlanMealInput } from "../ipc/bindings/PlanMealInput";
import type { PlannedMeal } from "../ipc/bindings/PlannedMeal";
import type { RecipeCard } from "../ipc/bindings/RecipeCard";
import type { RecipeKind } from "../ipc/bindings/RecipeKind";
import type { RecipeMedia } from "../ipc/bindings/RecipeMedia";
import type { RecipePreference } from "../ipc/bindings/RecipePreference";
import type { RecipeSuitability } from "../ipc/bindings/RecipeSuitability";
import type { RecipeView } from "../ipc/bindings/RecipeView";
import type { PlanDishInput } from "../ipc/bindings/food/PlanDishInput";
import type { ShoppingDetail } from "../ipc/bindings/food/ShoppingDetail";
import type { ShoppingGroup } from "../ipc/bindings/ShoppingGroup";
import type { ShoppingItem } from "../ipc/bindings/ShoppingItem";
import type { ShoppingWeek } from "../ipc/bindings/ShoppingWeek";
import { mockFoodTools } from "./foodToolsFixtures";
import { addDays, parseHour, weekStart } from "../shared/dates";

type Recipe = { id: string; name: string; kind: RecipeKind; minutes: number; ingredients: { key: string; grams: number }[]; steps: string[] };
type Photo = { file: string; title: string; author: string; license: string; licenseUrl?: string | null; sourceUrl: string };

/** Energy and protein of one serving. The last one has no photo. */
const AMOUNTS: Record<string, [number, number]> = {
  "salmon-teriyaki-plate": [528, 35], "shrimp-mango-bowl": [501, 35], "chicken-tikka-bowl": [492, 44], "mushroom-barley-bowl": [430, 17],
  "tuna-poke-bowl": [545, 44], "greek-lamb-bowl": [423, 39], "caprese-farro-salad": [469, 22], "salmon-avocado-salad": [507, 31],
  "beef-bolognese": [653, 44], "mussels-tomato": [527, 44], "white-bean-chorizo-stew": [457, 25], "chickpea-cod-stew": [526, 40],
  "lentil-tomato-egg-salad": [376, 23], "chicken-tomato-olive": [502, 51], "roasted-tomato-soup": [341, 15], "ricotta-fig-toast": [377, 12],
  "breakfast-burrito": [560, 26], "overnight-oats-kiwi": [390, 11], "toast-tuna-avocado": [296, 18], "pancakes-buckwheat-berries": [401, 18],
  "green-smoothie": [275, 11], "hummus-crudites": [253, 8], "snack-kiwi-cottage": [183, 15], "snack-mango-lime-yogurt": [172, 11],
};
const ALL = new Map((recipesJson.recipes as unknown as Recipe[]).map((r) => [r.id, r]));
const RECIPES = Object.keys(AMOUNTS).map((id) => ALL.get(id)!);
const INGREDIENTS = new Map(ingredientsJson.ingredients.map((i) => [i.key, i]));
const PHOTOS = photosJson as unknown as Record<string, Photo>;
const media = (p: Photo): RecipeMedia => ({ file: p.file, title: p.title, author: p.author, license: p.license, license_url: p.licenseUrl ?? null, source_url: p.sourceUrl });
const photoOf = (id: string) => (PHOTOS[id] ? media(PHOTOS[id]) : null);
const videoOf = (id: string) => (videosJson.videos as (Photo & { recipes: string[] })[]).find((v) => v.recipes.includes(id));

const at = (name: string, time: string): MealTime => ({ name, time });
export const SCHEDULES: MealTime[][] = [
  [at("Comida", "14:00"), at("Cena", "21:00")],
  [at("Desayuno", "08:30"), at("Comida", "14:00"), at("Cena", "21:00")],
  [at("Desayuno", "08:30"), at("Comida", "14:00"), at("Merienda", "17:30"), at("Cena", "21:00")],
  [at("Desayuno", "08:00"), at("Media mañana", "11:00"), at("Comida", "14:00"), at("Merienda", "17:30"), at("Cena", "21:00")],
];
/** Kinds of recipe of each meal of the day. */
const KINDS = (meal: string): RecipeKind[] => (meal === "Desayuno" ? ["breakfast"] : ["Merienda", "Media mañana"].includes(meal) ? ["snack"] : ["bowl", "salad", "warm_plate", "spoon", "wrap"]);

export const NEEDS_SETUP: FoodState = { status: "needs_setup", message: null, data: "ready", adoptable: false, settings: null, target: null, schedules: SCHEDULES };
export const REVIEWS: IngredientReview[] = [
  { food_id: "yogurt", name: "Yogur griego", origin: "dairy", allergens: ["milk"], may_contain: [], known: true, recipe_count: 31 },
  { food_id: "rice", name: "Arroz blanco", origin: "plant", allergens: [], may_contain: [], known: true, recipe_count: 48 },
  { food_id: "chorizo", name: "Chorizo", origin: "meat", allergens: [], may_contain: ["milk"], known: false, recipe_count: 4 },
];

const invalid = (field: string, message: string) => ({ kind: "validation", field, message });

export type FoodOptions = { state?: Partial<FoodState>; blocked?: string[]; review?: string[]; reviews?: IngredientReview[]; meals?: [date: string, slot: number, recipe: string, status?: PlannedMeal["status"]][] };

/** Food already set up, with three meals a day, unless `state` says otherwise. */
export function mockFoodState(o: FoodOptions = {}) {
  const state = {
    food: {
      ...NEEDS_SETUP,
      status: "ready",
      settings: { goal: "weight_maintenance", activity_level: "active_moderate", pattern: "omnivore", allergens: [], meals: SCHEDULES[1]!, cooking_time: "from20_to40", repeat_meals: true },
      target: { energy_kcal: 2150, protein_g: 130, carbs_g: 240, fat_g: 72 },
      ...o.state,
    } as FoodState,
    meals: [] as PlannedMeal[],
    marks: new Map<string, RecipePreference>(),
    reviews: o.reviews ?? [],
    ticked: new Set<string>(),
    removed: new Set<string>(),
    own: [] as { week: string; name: string }[],
    nextId: 1,
  };
  const slots = () => state.food.settings?.meals ?? SCHEDULES[1]!;
  const fit = (id: string): RecipeSuitability => (o.blocked?.includes(id) ? "blocked" : state.reviews.length > 0 && o.review?.includes(id) ? "needs_review" : "suitable");
  const card = (r: Recipe): RecipeCard => ({
    id: r.id, name: r.name, kind: r.kind, minutes: r.minutes, energy_kcal: AMOUNTS[r.id]![0], protein_g: AMOUNTS[r.id]![1], photo: photoOf(r.id)?.file ?? null,
    has_video: !!videoOf(r.id), ingredients: r.ingredients.map((i) => INGREDIENTS.get(i.key)!.nameEs), preference: state.marks.get(r.id) ?? null, taste: 0, suitability: fit(r.id),
  });
  const view = (id: string, servings: number): RecipeView => {
    const r = ALL.get(id)!;
    const [kcal, protein] = AMOUNTS[id]!;
    const v = videoOf(id);
    return {
      recipe_id: id, name: r.name, minutes: r.minutes, servings, energy_kcal: kcal * servings, protein_g: protein * servings, carbs_g: 48 * servings, fat_g: 18 * servings,
      ingredients: r.ingredients.map((i) => ({ name: INGREDIENTS.get(i.key)!.nameEs, amount: i.grams * servings, unit: "g" })),
      steps: r.steps.map((text) => ({ text, timer_min: Number(/(\d+) min/.exec(text)?.[1] ?? 0) || null })),
      photo: photoOf(id), video: v ? media(v) : null, preference: state.marks.get(id) ?? null, suitability: fit(id),
      reasons: fit(id) === "blocked" ? ["Contiene pescado"] : fit(id) === "needs_review" ? ["Yogur griego: falta tu confirmación"] : [],
    };
  };
  const find = (id: unknown) => {
    const m = state.meals.find((x) => x.id === id);
    if (!m) throw { kind: "not_found", field: null, message: "Esa comida ya no está en el plan." };
    return m;
  };
  const removed = new Map<number, PlannedMeal>();
  const pending = (id: unknown) => {
    const m = find(id);
    if (m.status === "completed") throw { kind: "conflict", field: null, message: "Esa comida ya está registrada: deshaz antes el registro." };
    return m;
  };
  const setServings = (m: PlannedMeal, n: number) => Object.assign(m, { servings: n, energy_kcal: AMOUNTS[m.recipe_id!]![0] * n, protein_g: AMOUNTS[m.recipe_id!]![1] * n });
  const add = (p: Pick<PlanMealInput, "date" | "slot" | "recipe_id"> & Partial<PlanMealInput>, generated: boolean): PlannedMeal => {
    const r = ALL.get(p.recipe_id)!;
    const old = p.replace_id ? pending(p.replace_id) : undefined;
    const meal: PlannedMeal = {
      id: state.nextId++, date: p.date, start_min: p.start_min ?? old?.start_min ?? parseHour(slots()[p.slot]!.time)!, duration_min: 30, slot: p.slot, slot_name: slots()[p.slot]!.name, name: r.name,
      recipe_id: r.id, dish_id: null, photo: photoOf(r.id)?.file ?? null, kind: r.kind, servings: 1, energy_kcal: 0, protein_g: 0, status: "planned", generated, blocked_foods: [], unconfirmed_foods: [],
    };
    setServings(meal, p.servings ?? 1);
    state.meals = [...state.meals.filter((m) => m !== old), meal].sort((a, b) => a.date.localeCompare(b.date) || a.start_min - b.start_min);
    return { ...meal };
  };
  for (const [date, slot, recipe_id, status] of o.meals ?? []) find(add({ date, slot, recipe_id }, true).id).status = status ?? "planned";

  const sum = (meals: PlannedMeal[], key: "energy_kcal" | "protein_g"): DayAmount => {
    const of = (status: PlannedMeal["status"]) => meals.filter((m) => m.status === status).reduce((n, m) => n + (m[key] ?? 0), 0);
    return { target: state.food.target?.[key] ?? null, eaten: of("completed"), planned: of("planned"), eaten_partial: false, planned_partial: false };
  };
  const amounts = (date: string) => {
    const meals = state.meals.filter((m) => m.date === date);
    return { energy_kcal: sum(meals, "energy_kcal"), protein_g: sum(meals, "protein_g") };
  };
  const fill = (date: string, today: string, replace: boolean) => {
    const monday = weekStart(date);
    const days = Array.from({ length: 7 }, (_, i) => addDays(monday, i)).filter((d) => d >= today);
    const old = replace ? state.meals.filter((m) => days.includes(m.date) && m.generated && m.status === "planned") : [];
    state.meals = state.meals.filter((m) => !old.includes(m));
    let [created, empty] = [0, 0];
    for (const [d, day] of days.entries())
      for (const [slot, s] of slots().entries()) {
        if (state.meals.some((m) => m.date === day && m.slot === slot)) continue;
        const usual = RECIPES.filter((r) => KINDS(s.name).includes(r.kind) && fit(r.id) === "suitable" && state.marks.get(r.id) !== "dislike");
        const r = usual[(d * 2 + slot + (replace ? 1 : 0)) % Math.max(1, usual.length)];
        if (r) add({ date: day, slot, recipe_id: r.id }, true);
        if (r) created++;
        else empty++;
      }
    return { created, replaced: old.length, empty };
  };
  const GROUP: Record<string, ShoppingGroup> = { vegetable: "vegetables", fruit: "fruit", carbohydrate: "grains", legume_mixed: "legumes", added_fat: "oils_fats", protein: "meat_poultry" };
  const shopping = (date: string): ShoppingWeek => {
    const week_start = weekStart(date);
    const need = new Map<string, number>();
    for (const m of state.meals.filter((x) => weekStart(x.date) === week_start && x.status === "planned")) for (const i of ALL.get(m.recipe_id!)!.ingredients) need.set(i.key, (need.get(i.key) ?? 0) + i.grams * m.servings);
    const row = (key: string, name: string, rest: Partial<ShoppingItem>): ShoppingItem => ({
      id: [...INGREDIENTS.keys()].indexOf(key) + 1, name, detail: null, group: "other", quantity: null, unit: "", note: null, done: state.ticked.has(key), at_home: false, own: false, home_amount: null, home_unknown: false, fixed: false, ...rest,
    });
    const items = [...need].map(([key, quantity]) => {
      const i = INGREDIENTS.get(key)!;
      return row(key, i.nameEs.replace(/ cocid[oa]s?$/, ""), { detail: i.nameEs, group: GROUP[i.role] ?? "other", quantity, unit: "g", note: / cocid/.test(i.nameEs) ? "cooked" : null });
    });
    const own = state.own.flatMap((x, n) => (x.week === week_start ? [row(x.name, x.name, { id: 9000 + n, own: true })] : []));
    // As in Rust: an emptied list still exists, but there is nothing to buy.
    return { week_start, has_meals: need.size > 0, items: [...items, ...own].filter((i) => !state.removed.has(keyOf(i.id))), removed: [...items, ...own].filter((i) => state.removed.has(keyOf(i.id))).map(({ id, name }) => ({ id, name })) };
  };
  const keyOf = (id: number) => (id >= 9000 ? state.own[id - 9000]!.name : [...INGREDIENTS.keys()][id - 1]!);

  const tools = mockFoodTools();
  const detail = (id: unknown): ShoppingDetail => {
    const i = [...new Set(state.meals.map((m) => weekStart(m.date)))].flatMap((w) => shopping(w).items).find((x) => x.id === id) ?? shopping("2026-12-10").items.find((x) => x.id === id)!;
    const fixed = tools.state.fixed.get(i.id) ?? null;
    const uses = i.own ? [] : state.meals.filter((m) => m.status === "planned").flatMap((m) => ALL.get(m.recipe_id!)!.ingredients.filter((x) => x.key === keyOf(i.id)).map((x) => ({ date: m.date, slot_name: m.slot_name, meal_name: m.name, amount: x.grams * m.servings })));
    return { id: i.id, food_id: i.own ? null : keyOf(i.id), name: i.name, detail: i.detail, group: i.group, unit: "g", note: i.note, own: i.own, planned: i.own ? null : i.quantity, fixed, home_amount: null, home_unknown: false, to_buy: fixed ?? i.quantity, uses, price: null, cost: null, currency: "EUR" };
  };

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    ...tools.handlers,
    food_get_shopping_item: (a) => detail(a.id),
    food_fix_shopping_item: (a) => {
      if (a.quantity === null) tools.state.fixed.delete(a.id as number);
      else tools.state.fixed.set(a.id as number, a.quantity as number);
      return detail(a.id);
    },
    food_set_shopping_section: (a) => ({ ...detail(a.id), group: a.group }),
    food_plan_dish: (a) => {
      const p = a.meal as PlanDishInput;
      const d = tools.state.dish_options.find((o) => o.dish.id === p.dish_id)!;
      const m = find(add({ date: p.date, slot: p.slot, recipe_id: "salmon-teriyaki-plate", replace_id: p.replace_id, start_min: p.start_min, servings: p.servings }, false).id);
      return { ...Object.assign(m, { name: d.dish.name, recipe_id: null, dish_id: p.dish_id, photo: null, energy_kcal: d.energy_kcal }) };
    },
    get_food_state: () => ({ ...state.food }),
    adopt_food_data: () => (state.food = { ...mockFoodState().state.food }),
    preview_food_target: (a): FoodTargetPreview => {
      const [low, high] = a.goal === "fat_loss" ? [1950, 2150] : a.goal === "muscle_gain" ? [2550, 2750] : [2350, 2550];
      const suggested = (low + high) / 2;
      const energy = (a.energyKcal as number | null) ?? suggested;
      if (energy < 800 || energy > 10000) throw invalid("energy_kcal", "Comer menos de 800 kcal al día solo se hace con seguimiento sanitario. Elige 800 o más.");
      const protein = (a.proteinG as number | null) ?? 120;
      return {
        suggested_kcal: suggested, suggested_protein_g: 120, energy_kcal: energy, protein_g: protein, carbs_g: 250, fat_g: 75,
        how: [`Gastas entre ${low} y ${high} kcal al día, según la ecuación de Mifflin-St Jeor y lo que te mueves.`, "Proteína: 1,6 g por kilo de peso, porque entrenas dos días o más a la semana."], warnings: energy < 1600 ? ["Es menos de lo que gasta tu cuerpo en reposo. No lo hagas sin un profesional sanitario."] : [],
      };
    },
    complete_food_setup: (a) => {
      const s = a.setup as FoodSetupInput;
      if (s.meal_times.some((t, i) => i > 0 && t <= s.meal_times[i - 1]!)) throw invalid("meal_times", "Las horas de las comidas tienen que ir en orden.");
      const names = SCHEDULES.find((x) => x.length === s.meal_times.length)!;
      state.food = {
        ...state.food,
        status: "ready",
        adoptable: false,
        settings: { goal: s.goal, activity_level: s.activity_level, pattern: s.pattern, allergens: s.allergens, meals: s.meal_times.map((time, i) => at(names[i]!.name, time)), cooking_time: s.cooking_time, repeat_meals: s.repeat_meals },
        target: { energy_kcal: s.energy_kcal, protein_g: s.protein_g, carbs_g: 250, fat_g: 75 },
      };
      return { ...state.food };
    },
    save_food_target: (a) => (state.food.target = { energy_kcal: a.energyKcal as number, protein_g: a.proteinG as number, carbs_g: 250, fat_g: 75 }),
    list_recipes: () => RECIPES.map(card),
    get_recipe: (a) => {
      if (a.mealId === null) return view(a.recipeId as string, (a.servings as number | null) ?? 1);
      const m = find(a.mealId);
      return view(m.recipe_id!, m.servings);
    },
    set_recipe_preference: (a) => {
      if (a.preference) state.marks.set(a.recipeId as string, a.preference as RecipePreference);
      else state.marks.delete(a.recipeId as string);
      return null;
    },
    list_ingredient_reviews: () => state.reviews,
    confirm_ingredient_reviews: (a) => {
      const done = (a.confirmed as IngredientReviewInput[]).map((c) => c.food_id);
      return (state.reviews = state.reviews.filter((r) => !done.includes(r.food_id)));
    },
    get_food_day: (a) => ({ date: a.date, meals: state.meals.filter((m) => m.date === a.date).map((m) => ({ ...m })), ...amounts(a.date as string) }),
    fill_meal_week: (a) => fill(a.date as string, a.today as string, a.replace as boolean),
    list_meal_options: (a) => RECIPES.filter((r) => KINDS(slots()[a.slot as number]!.name).includes(r.kind) && fit(r.id) === "suitable").map((r) => ({ recipe: card(r), servings: 1, energy_kcal: AMOUNTS[r.id]![0] })),
    plan_recipe: (a) => add(a.meal as PlanMealInput, false),
    move_meal: (a) => {
      const m = pending(a.id);
      if ((a.startMin as number) > 1410) throw invalid("start_min", "La hora no es válida.");
      Object.assign(m, { date: a.date, start_min: a.startMin });
      return { ...m };
    },
    update_meal: (a) => {
      const m = pending(a.id);
      if (a.servings !== null) setServings(m, a.servings as number);
      if (a.skipped !== null) m.status = a.skipped ? "skipped" : "planned";
      return { ...m };
    },
    remove_meal: (a) => {
      const m = pending(a.id);
      state.meals = state.meals.filter((x) => x !== m);
      removed.set(m.id, m);
      return null;
    },
    restore_meal: (a) => {
      const m = removed.get(a.id as number);
      if (!m) throw { kind: "conflict", field: null, message: "Esa comida ya no se puede recuperar." };
      removed.delete(m.id);
      state.meals.push(m);
      return { ...m };
    },
    log_meal: (a) => ({ ...Object.assign(find(a.id), { status: "completed" }) }),
    undo_meal_log: (a) => ({ ...Object.assign(find(a.id), { status: "planned" }) }),
    get_shopping_list: (a) => shopping(a.date as string),
    set_shopping_item: (a) => {
      const key = keyOf(a.id as number);
      if (a.checked === true) state.ticked.add(key);
      if (a.checked === false) state.ticked.delete(key);
      if (a.removed === true) state.removed.add(key);
      if (a.removed === false) state.removed.delete(key);
      return null;
    },
    add_shopping_item: (a) => {
      state.own.push({ week: weekStart(a.date as string), name: a.name as string });
      return shopping(a.date as string);
    },
    get_shopping_text: (a) =>
      shopping(a.date as string)
        .items.filter((i) => !i.done)
        .map((i) => `- ${i.name}`)
        .join("\n"),
    get_nutrition_week: (a): NutritionWeek => {
      const week_start = weekStart(a.date as string);
      return { week_start, days: Array.from({ length: 7 }, (_, i) => addDays(week_start, i)).map((date) => ({ date, ...amounts(date), training: null })), target: state.food.target, variety: [], recalculation: null };
    },
  };
  return { state, tools: tools.state, handlers };
}
export type FoodBackend = ReturnType<typeof mockFoodState>;
