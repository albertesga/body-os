// The rest of the food module: own dishes, foods, tastes, log, shopping, reports and files. Every
// amount is calculated by the engine in Rust.
import { invoke } from "@tauri-apps/api/core";
import type { Allergen } from "./bindings/Allergen";
import type { CookingPlan } from "./bindings/food/CookingPlan";
import type { Dish } from "./bindings/food/Dish";
import type { DishAdjustment } from "./bindings/food/DishAdjustment";
import type { DishCard } from "./bindings/food/DishCard";
import type { DishEvaluation } from "./bindings/food/DishEvaluation";
import type { DishInput } from "./bindings/food/DishInput";
import type { DishOption } from "./bindings/food/DishOption";
import type { DishProposal } from "./bindings/food/DishProposal";
import type { DishProposals } from "./bindings/food/DishProposals";
import type { DishWish } from "./bindings/food/DishWish";
import type { ExtraTarget } from "./bindings/food/ExtraTarget";
import type { FoodBackupChoice } from "./bindings/food/FoodBackupChoice";
import type { FoodDataFiles } from "./bindings/food/FoodDataFiles";
import type { FoodDayDetail } from "./bindings/food/FoodDayDetail";
import type { FoodExport } from "./bindings/food/FoodExport";
import type { FoodGroup } from "./bindings/food/FoodGroup";
import type { FoodImportChoice } from "./bindings/food/FoodImportChoice";
import type { FoodImported } from "./bindings/food/FoodImported";
import type { FoodLogDraft } from "./bindings/food/FoodLogDraft";
import type { FoodLogInput } from "./bindings/food/FoodLogInput";
import type { FoodNoteInput } from "./bindings/food/FoodNoteInput";
import type { FoodOpinion } from "./bindings/food/FoodOpinion";
import type { FoodOrigin } from "./bindings/FoodOrigin";
import type { FoodPage } from "./bindings/food/FoodPage";
import type { FoodPrice } from "./bindings/food/FoodPrice";
import type { FoodReport } from "./bindings/food/FoodReport";
import type { FoodSearch } from "./bindings/food/FoodSearch";
import type { FoodSheet } from "./bindings/food/FoodSheet";
import type { FoodTargets } from "./bindings/food/FoodTargets";
import type { FoodTastes } from "./bindings/food/FoodTastes";
import type { FoodTemplate } from "./bindings/food/FoodTemplate";
import type { FoodTrends } from "./bindings/food/FoodTrends";
import type { KeepingGuide } from "./bindings/food/KeepingGuide";
import type { LabelCheck } from "./bindings/food/LabelCheck";
import type { LogChange } from "./bindings/food/LogChange";
import type { LogDraftOf } from "./bindings/food/LogDraftOf";
import type { LoggedFood } from "./bindings/food/LoggedFood";
import type { MealDraft } from "./bindings/food/MealDraft";
import type { NewExclusion } from "./bindings/food/NewExclusion";
import type { NewPrice } from "./bindings/food/NewPrice";
import type { NewTemplate } from "./bindings/food/NewTemplate";
import type { OnHand } from "./bindings/food/OnHand";
import type { OwnFoodInput } from "./bindings/food/OwnFoodInput";
import type { Pantry } from "./bindings/food/Pantry";
import type { Period } from "./bindings/food/Period";
import type { PlanDishInput } from "./bindings/food/PlanDishInput";
import type { PlannedMeal } from "./bindings/PlannedMeal";
import type { PreferenceLevel } from "./bindings/food/PreferenceLevel";
import type { PreparedEnd } from "./bindings/food/PreparedEnd";
import type { PreparedFood } from "./bindings/food/PreparedFood";
import type { PreparedInput } from "./bindings/food/PreparedInput";
import type { RecipeView } from "./bindings/RecipeView";
import type { RepeatedMeal } from "./bindings/food/RepeatedMeal";
import type { ReportFormat } from "./bindings/food/ReportFormat";
import type { ReportPeriod } from "./bindings/food/ReportPeriod";
import type { SavedDish } from "./bindings/food/SavedDish";
import type { ShoppingDetail } from "./bindings/food/ShoppingDetail";
import type { ShoppingFile } from "./bindings/food/ShoppingFile";
import type { ShoppingGroup } from "./bindings/ShoppingGroup";
import type { StoredShopping } from "./bindings/food/StoredShopping";
import type { SwapOption } from "./bindings/food/SwapOption";
import type { TasteSubject } from "./bindings/food/TasteSubject";
import type { TrainingExtra } from "./bindings/food/TrainingExtra";
import type { UseTemplate } from "./bindings/food/UseTemplate";
import type { UsedTemplate } from "./bindings/food/UsedTemplate";
import type { VarietyGoal } from "./bindings/food/VarietyGoal";
import type { WeekCosts } from "./bindings/food/WeekCosts";

export const foodApi = {
  getCosts: (date: string) => invoke<WeekCosts>("food_get_costs", { date }),
  listPrices: (foodId: string) => invoke<FoodPrice[]>("food_list_prices", { foodId }),
  addPrice: (price: NewPrice) => invoke<FoodPrice[]>("food_add_price", { price }),
  /** The currency of the prices written from now on. The old ones keep theirs. */
  setCurrency: (currency: string) => invoke<string>("food_set_currency", { currency }),
  getDataFiles: () => invoke<FoodDataFiles>("food_get_data_files"),
  /** Reads a file and says what would come out of it. Nothing is saved. */
  pickImport: () => invoke<FoodImportChoice | null>("food_pick_import"),
  commitImport: (choice: number, busyDays: string[], acceptLicense: boolean) => invoke<FoodImported>("food_commit_import", { choice, busyDays, acceptLicense }),
  /** Saves the data where the user says. Returns the name of the file, or `null` if they cancel. */
  exportData: (data: FoodExport) => invoke<string | null>("food_export_data", { export: data }),
  createBackup: () => invoke<string | null>("food_create_backup"),
  /** Checks a copy whole. The data stay as they are until the user confirms. */
  pickBackup: () => invoke<FoodBackupChoice | null>("food_pick_backup"),
  /** The same with a copy the app made, by the name `food_get_data_files` gives. */
  openCopy: (name: string) => invoke<FoodBackupChoice>("food_open_copy", { name }),
  restoreBackup: (choice: number, word: string) => invoke<FoodDataFiles>("food_restore_backup", { choice, word }),
  /** Deletes everything of Comida. Without `keep_copy`, the copies the app made go too. */
  deleteData: (words: string, keepCopy: boolean) => invoke<FoodDataFiles>("food_delete_data", { words, keepCopy }),
  listDishes: () => invoke<DishCard[]>("food_list_dishes"),
  getDish: (id: number | null, recipeId: string | null) => invoke<Dish>("food_get_dish", { id, recipeId }),
  evaluateDish: (draft: MealDraft) => invoke<DishEvaluation>("food_evaluate_dish", { draft }),
  saveDish: (dish: DishInput, today: string) => invoke<SavedDish>("food_save_dish", { dish, today }),
  updateDishMeals: (id: number, today: string) => invoke<number>("food_update_dish_meals", { id, today }),
  duplicateDish: (id: number) => invoke<Dish>("food_duplicate_dish", { id }),
  /** Only what is sent changes. */
  markDish: (id: number, favorite: boolean | null, archived: boolean | null) => invoke<null>("food_mark_dish", { id, favorite, archived }),
  listDishOptions: (slot: number) => invoke<DishOption[]>("food_list_dish_options", { slot }),
  planDish: (meal: PlanDishInput) => invoke<PlannedMeal>("food_plan_dish", { meal }),
  getDishRecipe: (id: number, servings: number) => invoke<RecipeView>("food_get_dish_recipe", { id, servings }),
  searchFoods: (query: FoodSearch) => invoke<FoodPage>("food_search_foods", { query }),
  listFoodGroups: () => invoke<FoodGroup[]>("food_list_food_groups"),
  getFood: (id: string) => invoke<FoodSheet>("food_get_food", { id }),
  /** Only looks at the figures: nothing is saved. */
  checkLabel: (food: OwnFoodInput) => invoke<LabelCheck>("food_check_label", { food }),
  saveOwnFood: (food: OwnFoodInput, corrects: string | null) => invoke<FoodSheet>("food_save_own_food", { food, corrects }),
  duplicateFood: (id: string) => invoke<FoodSheet>("food_duplicate_food", { id }),
  setOpinion: (id: string, opinion: FoodOpinion) => invoke<FoodSheet>("food_set_opinion", { id, opinion }),
  confirmAllergens: (id: string, origin: FoodOrigin, allergens: Allergen[]) => invoke<FoodSheet>("food_confirm_allergens", { id, origin, allergens }),
  getDayDetail: (date: string) => invoke<FoodDayDetail>("food_get_day_detail", { date }),
  getTrends: (period: Period, today: string) => invoke<FoodTrends>("food_get_trends", { period, today }),
  getReport: (period: ReportPeriod, date: string, today: string) => invoke<FoodReport>("food_get_report", { period, date, today }),
  /** Name of the saved file, or `null` when the user closes the dialog. */
  saveReport: (period: ReportPeriod, date: string, format: ReportFormat, today: string) => invoke<string | null>("food_save_report", { period, date, format, today }),
  getLogDraft: (of: LogDraftOf, servings: number | null) => invoke<FoodLogDraft>("food_get_log_draft", { of, servings }),
  logFood: (log: FoodLogInput, today: string) => invoke<LoggedFood>("food_log", { log, today }),
  correctLog: (id: number, change: LogChange, today: string) => invoke<LoggedFood>("food_correct_log", { id, change, today }),
  voidLog: (id: number) => invoke<null>("food_void_log", { id }),
  addNote: (note: FoodNoteInput) => invoke<null>("food_add_note", { note }),
  getOnHand: () => invoke<OnHand>("food_get_on_hand"),
  /** Replaces the chosen ingredients. Without any, the gallery is the usual one. */
  setOnHand: (ids: string[]) => invoke<OnHand>("food_set_on_hand", { ids }),
  getPantry: () => invoke<Pantry>("food_get_pantry"),
  setPantry: (foodId: string, quantity: number | null, note: string | null) => invoke<Pantry>("food_set_pantry", { foodId, quantity, note }),
  removePantry: (foodId: string, used: boolean) => invoke<Pantry>("food_remove_pantry", { foodId, used }),
  getCookingPlan: (from: string, to: string) => invoke<CookingPlan>("food_get_cooking_plan", { from, to }),
  getKeepingGuide: () => invoke<KeepingGuide>("food_get_keeping_guide"),
  openKeepingSource: (sourceId: string) => invoke<null>("food_open_keeping_source", { sourceId }),
  savePrepared: (prepared: PreparedInput, today: string) => invoke<PreparedFood[]>("food_save_prepared", { prepared, today }),
  finishPrepared: (id: number, end: PreparedEnd) => invoke<PreparedFood[]>("food_finish_prepared", { id, end }),
  adjustDish: (draft: MealDraft, adjustment: DishAdjustment) => invoke<DishProposal>("food_adjust_dish", { draft, adjustment }),
  listDishSwaps: (draft: MealDraft, position: number) => invoke<SwapOption[]>("food_list_dish_swaps", { draft, position }),
  proposeDishes: (wish: DishWish) => invoke<DishProposals>("food_propose_dishes", { wish }),
  getShoppingItem: (id: number) => invoke<ShoppingDetail>("food_get_shopping_item", { id }),
  fixShoppingItem: (id: number, quantity: number | null) => invoke<ShoppingDetail>("food_fix_shopping_item", { id, quantity }),
  setShoppingSection: (id: number, group: ShoppingGroup) => invoke<ShoppingDetail>("food_set_shopping_section", { id, group }),
  storeShopping: (date: string) => invoke<StoredShopping>("food_store_shopping", { date }),
  /** Name of the file, or `null` if the user closed the dialog. */
  saveShoppingList: (date: string, format: ShoppingFile) => invoke<string | null>("food_save_shopping_list", { date, format }),
  getTargets: () => invoke<FoodTargets>("food_get_targets"),
  saveExtraTargets: (extra: ExtraTarget) => invoke<FoodTargets>("food_save_extra_targets", { extra }),
  saveMealShares: (pct: number[]) => invoke<FoodTargets>("food_save_meal_shares", { pct }),
  saveRules: (training: TrainingExtra | null, variety: VarietyGoal) => invoke<FoodTargets>("food_save_rules", { training, variety }),
  getTastes: () => invoke<FoodTastes>("food_get_tastes"),
  setTaste: (subject: TasteSubject, level: PreferenceLevel) => invoke<FoodTastes>("food_set_taste", { subject, level }),
  addExclusions: (exclusion: NewExclusion, today: string) => invoke<FoodTastes>("food_add_exclusions", { exclusion, today }),
  removeExclusion: (id: number) => invoke<FoodTastes>("food_remove_exclusion", { id }),
  removeRestriction: (index: number, name: string) => invoke<FoodTastes>("food_remove_restriction", { index, name }),
  setLearning: (on: boolean, forget: boolean) => invoke<FoodTastes>("food_set_learning", { on, forget }),
  decideSuggestion: (id: number, accept: boolean) => invoke<FoodTastes>("food_decide_suggestion", { id, accept }),
  repeatMeal: (id: number, dates: string[], replace: boolean, today: string) => invoke<RepeatedMeal>("food_repeat_meal", { id, dates, replace, today }),
  listTemplates: () => invoke<FoodTemplate[]>("food_list_templates"),
  saveTemplate: (template: NewTemplate) => invoke<FoodTemplate[]>("food_save_template", { template }),
  useTemplate: (template: UseTemplate, today: string) => invoke<UsedTemplate>("food_use_template", { template, today }),
  deleteTemplate: (id: number) => invoke<FoodTemplate[]>("food_delete_template", { id }),
};
