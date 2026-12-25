// The tools of Comida in memory: `food/tools.json` holds real answers of the engine over an
// invented history. Only the rules the screens depend on are repeated here.
import type { Dish } from "../ipc/bindings/food/Dish";
import type { DishCard } from "../ipc/bindings/food/DishCard";
import type { DishEvaluation } from "../ipc/bindings/food/DishEvaluation";
import type { DishInput } from "../ipc/bindings/food/DishInput";
import type { DishOption } from "../ipc/bindings/food/DishOption";
import type { DishProposal } from "../ipc/bindings/food/DishProposal";
import type { DishProposals } from "../ipc/bindings/food/DishProposals";
import type { CookingPlan } from "../ipc/bindings/food/CookingPlan";
import type { FoodDataFiles } from "../ipc/bindings/food/FoodDataFiles";
import type { FoodDayDetail } from "../ipc/bindings/food/FoodDayDetail";
import type { FoodGroup } from "../ipc/bindings/food/FoodGroup";
import type { FoodHit } from "../ipc/bindings/food/FoodHit";
import type { FoodLogDraft } from "../ipc/bindings/food/FoodLogDraft";
import type { FoodLogInput } from "../ipc/bindings/food/FoodLogInput";
import type { FoodOpinion } from "../ipc/bindings/food/FoodOpinion";
import type { PreferenceLevel } from "../ipc/bindings/food/PreferenceLevel";
import type { FoodPage } from "../ipc/bindings/food/FoodPage";
import type { FoodPrice } from "../ipc/bindings/food/FoodPrice";
import type { FoodReport } from "../ipc/bindings/food/FoodReport";
import type { FoodSearch } from "../ipc/bindings/food/FoodSearch";
import type { FoodSheet } from "../ipc/bindings/food/FoodSheet";
import type { FoodTargets } from "../ipc/bindings/food/FoodTargets";
import type { FoodTastes } from "../ipc/bindings/food/FoodTastes";
import type { FoodTemplate } from "../ipc/bindings/food/FoodTemplate";
import type { FoodTrends } from "../ipc/bindings/food/FoodTrends";
import type { KeepingGuide } from "../ipc/bindings/food/KeepingGuide";
import type { LogDraftOf } from "../ipc/bindings/food/LogDraftOf";
import type { MealDraft } from "../ipc/bindings/food/MealDraft";
import type { NewExclusion } from "../ipc/bindings/food/NewExclusion";
import type { NewTemplate } from "../ipc/bindings/food/NewTemplate";
import type { OnHand } from "../ipc/bindings/food/OnHand";
import type { Pantry } from "../ipc/bindings/food/Pantry";
import type { PreparedInput } from "../ipc/bindings/food/PreparedInput";
import type { ShoppingDetail } from "../ipc/bindings/food/ShoppingDetail";
import type { SwapOption } from "../ipc/bindings/food/SwapOption";
import type { TasteSubject } from "../ipc/bindings/food/TasteSubject";
import type { WeekCosts } from "../ipc/bindings/food/WeekCosts";
import type { RecipeView } from "../ipc/bindings/RecipeView";
import toolsJson from "./food/tools.json";

/** The foods of the sample, by a short name. */
type Key = "banana" | "chicken" | "rice" | "broccoli" | "oil" | "tomato" | "lentils";
export type FoodSample = {
  ids: Record<Key, string>;
  day: FoodDayDetail;
  targets: FoodTargets;
  trends: FoodTrends;
  report: FoodReport;
  groups: FoodGroup[];
  search: Record<string, FoodPage>;
  sheet: FoodSheet;
  own_food: FoodSheet;
  prices: FoodPrice[];
  pantry: Pantry;
  on_hand: OnHand;
  cooking: CookingPlan;
  guide: KeepingGuide;
  shopping_details: ShoppingDetail[];
  costs: WeekCosts;
  dishes: DishCard[];
  dish_bowl: Dish;
  dish_lentils: Dish;
  dish_from_recipe: Dish;
  dish_recipe: RecipeView;
  dish_options: DishOption[];
  adjusted: DishProposal;
  swaps: SwapOption[];
  proposals: DishProposals;
  tastes: FoodTastes;
  templates: FoodTemplate[];
  draft_planned: FoodLogDraft;
  draft_planned_two: FoodLogDraft;
  draft_log: FoodLogDraft;
  draft_log_banana: FoodLogDraft;
  draft_recipe: FoodLogDraft;
  draft_dish: FoodLogDraft;
};
export const FOOD = toolsJson as unknown as FoodSample;

const copy = <T>(x: T): T => structuredClone(x);
const invalid = (field: string, message: string) => ({ kind: "validation", field, message });
const plain = (s: string) => s.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
/** Every food any answer has, without repeating them. */
const HITS = [...new Map(Object.values(FOOD.search).flatMap((p) => p.foods.map((f) => [f.id, f] as const))).values()];

/** What each food gives per gram, from the dishes of the sample. */
const LINES = [FOOD.dish_bowl, FOOD.dish_lentils].flatMap((d) => d.evaluation.lines).concat(FOOD.draft_log_banana.evaluation.lines, FOOD.draft_planned.evaluation.lines, FOOD.draft_recipe.evaluation.lines);

/** The energy and protein of a draft in proportion; the engine does the real sum. */
export function evaluated(draft: MealDraft): DishEvaluation {
  const known = [FOOD.draft_planned, FOOD.draft_planned_two, FOOD.draft_log, FOOD.draft_recipe, FOOD.draft_dish, FOOD.dish_bowl, FOOD.dish_lentils, FOOD.dish_from_recipe].find((x) => JSON.stringify(x.draft) === JSON.stringify(draft));
  if (known) return copy(known.evaluation);
  const lines = draft.ingredients.map((i) => {
    const line = LINES.find((l) => l.food_id === i.foodId);
    const hit = HITS.find((f) => f.id === i.foodId);
    const portion = i.quantity.unit === "portion" ? (line?.portions.find((p) => p.label === i.quantity.portionLabel)?.gramWeight ?? 1) : 1;
    const amount = i.quantity.amount * portion;
    const per = line && line.energy_kcal !== null ? line.energy_kcal / line.amount : (hit?.energy_kcal ?? 0) / 100;
    return { food_id: i.foodId, name: line?.name ?? hit?.name ?? i.foodId, state: line?.state ?? hit?.state ?? ("unspecified" as const), unit: line?.unit ?? hit?.unit ?? ("g" as const), amount, energy_kcal: per * amount, portions: line?.portions ?? [], blocked: line?.blocked ?? null };
  });
  const energy = lines.reduce((n, l) => n + l.energy_kcal, 0) / draft.servings;
  const part = (share: number) => ({ value: energy * share, missing: [] });
  return { lines, per_serving: { energy_kcal: part(1), protein_g: part(0.06), carbs_g: part(0.11), fat_g: part(0.03), fiber_g: part(0.01) } };
}

export function mockFoodTools() {
  const s = {
    ...copy(FOOD),
    files: { copies: [{ name: "comida-20261209-1010.foodbackup", reason: "restore", created_at: "2026-12-09T10:10:00Z" }], restore_word: "RESTAURAR", delete_words: "BORRAR TODO" } as FoodDataFiles,
    logged: [] as FoodLogInput[],
    fixed: new Map<number, number>(),
    nextId: 700,
  };
  const dishes = new Map<number, Dish>([s.dish_bowl, s.dish_lentils].map((d) => [d.id!, d]));
  const cardOf = (d: Dish): DishCard => ({
    id: d.id!, name: d.name, servings: d.draft.servings, ingredient_count: d.draft.ingredients.length, energy_kcal: d.evaluation.per_serving.energy_kcal.value, protein_g: d.evaluation.per_serving.protein_g.value,
    tags: d.tags, favorite: d.favorite, archived: d.archived, adapted_from: d.adapted_from,
  });
  const hit = (id: string): FoodHit | undefined => HITS.find((f) => f.id === id);
  const sheetOf = (id: string): FoodSheet => {
    if (s.own_food.food.id === id) return s.own_food;
    if (s.sheet.food.id === id) return s.sheet;
    const f = hit(id);
    if (!f) throw { kind: "not_found", field: null, message: "Ese alimento ya no está." };
    return { ...s.sheet, food: f };
  };
  const onHand = (): OnHand => ({ ...s.on_hand, recipes: s.on_hand.chosen.length > 0 ? FOOD.on_hand.recipes : [] });

  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    food_search_foods: (a) => {
      const q = a.query as FoodSearch;
      const wanted = plain(q.text);
      const all = [s.own_food.food, ...HITS].filter((f) => plain(f.name).includes(wanted) && (q.filter !== "own" || f.source === "own") && (q.filter !== "at_home" || f.at_home));
      return { foods: all.slice(q.offset, q.offset + 12), has_more: all.length > q.offset + 12 };
    },
    food_list_food_groups: () => s.groups,
    food_get_food: (a) => copy(sheetOf(a.id as string)),
    food_check_label: () => ({ warnings: [], energy_from_macros: null }),
    food_save_own_food: (a) => (s.own_food = { ...s.own_food, food: { ...s.own_food.food, name: (a.food as { name: string }).name } }),
    food_duplicate_food: () => copy(s.own_food),
    food_set_opinion: (a) => {
      const f = sheetOf(a.id as string);
      const o = a.opinion as FoodOpinion;
      return copy({ ...f, food: { ...f.food, level: o.level ?? f.food.level }, prep_minutes: o.prep_minutes });
    },
    food_confirm_allergens: (a) => copy(sheetOf(a.id as string)),

    food_list_dishes: () => [...dishes.values()].map(cardOf),
    food_get_dish: (a) => copy(a.recipeId ? s.dish_from_recipe : dishes.get(a.id as number)),
    food_evaluate_dish: (a) => evaluated(a.draft as MealDraft),
    food_save_dish: (a) => {
      const d = a.dish as DishInput;
      const id = d.id ?? s.nextId++;
      const saved: Dish = { favorite: false, archived: false, adapted_from: d.recipe_id ? s.dish_from_recipe.name : null, ...dishes.get(id), ...d, id, evaluation: evaluated(d.draft) };
      dishes.set(id, saved);
      return { dish: copy(saved), outdated_meals: 0 };
    },
    food_update_dish_meals: () => 1,
    food_duplicate_dish: (a) => {
      const d = { ...copy(dishes.get(a.id as number)!), id: s.nextId++ };
      d.name = `${d.name} (copia)`;
      dishes.set(d.id, d);
      return d;
    },
    food_mark_dish: (a) => {
      const d = dishes.get(a.id as number)!;
      if (a.favorite !== null) d.favorite = a.favorite as boolean;
      if (a.archived !== null) d.archived = a.archived as boolean;
      return null;
    },
    food_get_dish_recipe: () => copy(s.dish_recipe),
    food_list_dish_options: () => s.dish_options,
    food_adjust_dish: () => copy(s.adjusted),
    food_list_dish_swaps: () => copy(s.swaps),
    food_propose_dishes: () => copy(s.proposals),

    food_get_log_draft: (a) => {
      const of = a.of as LogDraftOf;
      if (of.kind === "planned") return copy(a.servings === null || a.servings === s.draft_planned.servings ? s.draft_planned : { ...s.draft_planned_two, servings: a.servings });
      return copy(of.kind === "recipe" ? s.draft_recipe : of.kind === "dish" ? s.draft_dish : of.log_id === s.day.eaten.find((e) => e.meal_id === null)?.log_id ? s.draft_log_banana : s.draft_log);
    },
    food_log: (a) => {
      const log = a.log as FoodLogInput;
      if (log.date > (a.today as string)) throw invalid("date", "Todavía no ha llegado ese día.");
      s.logged.push(log);
      return { date: log.date, warnings: [] };
    },
    food_correct_log: () => ({ date: s.day.date, warnings: [] }),
    food_void_log: (a) => {
      s.day.eaten = s.day.eaten.filter((e) => e.log_id !== a.id);
      return null;
    },
    food_add_note: (a) => {
      const n = a.note as { log_id: number | null; text: string };
      (n.log_id === null ? s.day.notes : s.day.eaten.find((e) => e.log_id === n.log_id)!.notes).push({ text: n.text });
      return null;
    },
    food_get_day_detail: (a) => copy({ ...s.day, date: a.date }),
    food_get_trends: () => s.trends,
    food_get_report: () => s.report,
    food_save_report: (a) => `informe-comida.${String(a.format)}`,

    food_get_on_hand: onHand,
    food_set_on_hand: (a) => {
      s.on_hand.chosen = a.ids as string[];
      return onHand();
    },
    food_get_pantry: () => copy(s.pantry),
    food_set_pantry: (a) => {
      const id = a.foodId as string;
      const old = s.pantry.items.find((i) => i.food_id === id);
      const item = { food_id: id, name: old?.name ?? hit(id)!.name, unit: old?.unit ?? hit(id)!.unit, quantity: a.quantity as number | null, note: a.note as string | null };
      s.pantry.items = [...s.pantry.items.filter((i) => i !== old), item];
      return copy(s.pantry);
    },
    food_remove_pantry: (a) => {
      s.pantry.items = s.pantry.items.filter((i) => i.food_id !== a.foodId);
      return copy(s.pantry);
    },
    food_get_cooking_plan: () => s.cooking,
    food_get_keeping_guide: () => s.guide,
    food_open_keeping_source: () => null,
    food_save_prepared: (a) => {
      const { food_id, name, cooked_on, quantity_g, storage, use_by, note, sheet_id } = a.prepared as PreparedInput;
      s.pantry.prepared.push({ id: s.nextId++, food_id, name, cooked_on, quantity_g, storage, use_by, note, sheet_id });
      return s.pantry.prepared;
    },
    food_finish_prepared: (a) => (s.pantry.prepared = s.pantry.prepared.filter((p) => p.id !== a.id)),

    food_store_shopping: () => ({ stored: 2, skipped: [], list: { week_start: s.costs.week_start, has_meals: true, items: [], removed: [] } }),
    food_save_shopping_list: (a) => (a.format === "csv" ? "compra.csv" : "compra.txt"),
    food_get_costs: (a) => ({ ...s.costs, week_start: a.date }),
    food_list_prices: () => s.prices,
    food_add_price: () => s.prices,
    food_set_currency: (a) => (s.costs.currency = a.currency as string),

    food_get_targets: () => copy(s.targets),
    food_save_extra_targets: (a) => copy(Object.assign(s.targets, { extra: a.extra })),
    food_save_meal_shares: (a) => {
      s.targets.meals.forEach((m, i) => (m.pct = (a.pct as number[])[i]!));
      return copy(s.targets);
    },
    food_save_rules: (a) => copy(Object.assign(s.targets, { training: a.training, variety: a.variety })),
    food_get_tastes: () => copy(s.tastes),
    food_set_taste: (a) => {
      const subject = a.subject as TasteSubject;
      const same = s.tastes.tastes.find((t) => JSON.stringify(t.subject) === JSON.stringify(subject));
      const name = subject.kind === "food" ? hit(subject.food_id)!.name : subject.kind === "group" ? s.groups.find((g) => g.id === subject.group_id)!.name : "A la plancha";
      if (same) same.level = a.level as PreferenceLevel;
      else s.tastes.tastes.push({ subject, name, level: a.level as PreferenceLevel });
      return copy(s.tastes);
    },
    food_add_exclusions: (a) => {
      const e = a.exclusion as NewExclusion;
      for (const value of e.values) s.tastes.exclusions.push({ id: s.nextId++, kind: e.kind, scope: e.scope, name: s.groups.find((g) => g.id === value)?.name ?? hit(value)?.name ?? value, note: e.note, ends_on: e.ends_on, active: true });
      return copy(s.tastes);
    },
    food_remove_exclusion: (a) => {
      s.tastes.exclusions = s.tastes.exclusions.filter((e) => e.id !== a.id);
      return copy(s.tastes);
    },
    food_remove_restriction: (a) => {
      s.tastes.restrictions = s.tastes.restrictions.filter((r) => r.index !== a.index);
      return copy(s.tastes);
    },
    food_set_learning: (a) => copy(Object.assign(s.tastes, { learning: a.on, ...(a.forget ? { observed: 0, suggestions: [] } : {}) })),
    food_decide_suggestion: (a) => {
      s.tastes.suggestions = s.tastes.suggestions.filter((x) => x.id !== a.id);
      return copy(s.tastes);
    },

    food_repeat_meal: (a) => ({ created: (a.dates as string[]).length, replaced: 0, kept: [] }),
    food_list_templates: () => copy(s.templates),
    food_save_template: (a) => {
      const t = a.template as NewTemplate;
      s.templates.push({ id: s.nextId++, name: t.name, kind: t.kind, meals: s.templates.find((x) => x.kind === t.kind)!.meals });
      return copy(s.templates);
    },
    food_use_template: () => ({ created: 6, replaced: 0, kept: 1, warnings: [] }),
    food_delete_template: (a) => (s.templates = s.templates.filter((t) => t.id !== a.id)),

    food_get_data_files: () => copy(s.files),
    food_pick_import: () => null,
    food_commit_import: () => ({ kind: "foods", created: 1, skipped: 0, errors: 0 }),
    food_export_data: () => "comida.zip",
    food_create_backup: () => "comida.foodbackup",
    food_pick_backup: () => null,
    food_open_copy: (a) => ({ choice: 3, name: a.name, created_at: "2026-12-09T10:10:00Z" }),
    food_restore_backup: () => copy(s.files),
    food_delete_data: () => copy(s.files),
  };
  return { state: s, handlers };
}
export type FoodTools = ReturnType<typeof mockFoodTools>;
