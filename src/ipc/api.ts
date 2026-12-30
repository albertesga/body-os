// Typed wrappers around the Tauri commands. The WebView has no other way to reach data.
import { invoke } from "@tauri-apps/api/core";
import type { AnatomyCatalog } from "./bindings/AnatomyCatalog";
import type { AppPreferences } from "./bindings/AppPreferences";
import type { AssessmentLibrary } from "./bindings/AssessmentLibrary";
import type { CustomMetric } from "./bindings/CustomMetric";
import type { ExerciseMark } from "./bindings/ExerciseMark";
import type { ExerciseMarks } from "./bindings/ExerciseMarks";
import type { TrainingGuides } from "./bindings/TrainingGuides";
import type { MarkInput } from "./bindings/MarkInput";
import type { CustomMetricInput } from "./bindings/CustomMetricInput";
import type { MetricHistory } from "./bindings/MetricHistory";
import type { MonthComparison } from "./bindings/MonthComparison";
import type { ReadinessCheck } from "./bindings/ReadinessCheck";
import type { ReadinessItem } from "./bindings/ReadinessItem";
import type { RecordOutcome } from "./bindings/RecordOutcome";
import type { ResultInput } from "./bindings/ResultInput";
import type { SideComparison } from "./bindings/SideComparison";
import type { CalendarEntry } from "./bindings/CalendarEntry";
import type { CalendarView } from "./bindings/CalendarView";
import type { EntryAction } from "./bindings/EntryAction";
import type { EntryChangeResult } from "./bindings/EntryChangeResult";
import type { GeneratedPlan } from "./bindings/GeneratedPlan";
import type { NewCalendarEntry } from "./bindings/NewCalendarEntry";
import type { NewRoutineInput } from "./bindings/NewRoutineInput";
import type { PadelMatch } from "./bindings/PadelMatch";
import type { PadelMatchInput } from "./bindings/PadelMatchInput";
import type { PatternSlot } from "./bindings/PatternSlot";
import type { PlanOverview } from "./bindings/PlanOverview";
import type { RoutineItem } from "./bindings/RoutineItem";
import type { RoutineVersion } from "./bindings/RoutineVersion";
import type { RoutineVersionInput } from "./bindings/RoutineVersionInput";
import type { WeeklyVolume } from "./bindings/WeeklyVolume";
import type { IslandChangeResult } from "./bindings/IslandChangeResult";
import type { IslandInput } from "./bindings/IslandInput";
import type { PlanTheme } from "./bindings/PlanTheme";
import type { ProposedSession } from "./bindings/ProposedSession";
import type { ThemeInput } from "./bindings/ThemeInput";
import type { WeekPlan } from "./bindings/WeekPlan";
import type { WeekProposal } from "./bindings/WeekProposal";
import type { AppError } from "./bindings/AppError";
import type { CalendarSyncInput } from "./bindings/CalendarSyncInput";
import type { CalendarSyncState } from "./bindings/CalendarSyncState";
import type { PauseAnswer } from "./bindings/PauseAnswer";
import type { SyncReport } from "./bindings/SyncReport";
import type { ActivityView } from "./bindings/ActivityView";
import type { SleepNightView } from "./bindings/SleepNightView";
import type { BatchMeta } from "./bindings/BatchMeta";
import type { ComparisonMetric } from "./bindings/ComparisonMetric";
import type { ComparisonView } from "./bindings/ComparisonView";
import type { ConfirmInput } from "./bindings/ConfirmInput";
import type { DataKind } from "./bindings/DataKind";
import type { DuplicateReport } from "./bindings/DuplicateReport";
import type { ImportAnalysis } from "./bindings/ImportAnalysis";
import type { ImportResult } from "./bindings/ImportResult";
import type { IntegrationInfo } from "./bindings/IntegrationInfo";
import type { Mapping } from "./bindings/Mapping";
import type { SeriesView } from "./bindings/SeriesView";
import type { CustomExerciseInput } from "./bindings/CustomExerciseInput";
import type { Exercise } from "./bindings/Exercise";
import type { ExerciseFilters } from "./bindings/ExerciseFilters";
import type { ExerciseLibrary } from "./bindings/ExerciseLibrary";
import type { SelectionEntry } from "./bindings/SelectionEntry";
import type { SelectionPeriod } from "./bindings/SelectionPeriod";
import type { SelectionUpdate } from "./bindings/SelectionUpdate";
import type { FullCopies } from "./bindings/FullCopies";
import type { FullCopyChoice } from "./bindings/FullCopyChoice";
import type { RestoredCopy } from "./bindings/RestoredCopy";
import type { SavedCopy } from "./bindings/SavedCopy";
import type { UserProfile } from "./bindings/UserProfile";
import type { UserProfileInput } from "./bindings/UserProfileInput";
import type { DecisionKind } from "./bindings/DecisionKind";
import type { ExerciseProgress } from "./bindings/ExerciseProgress";
import type { FinishResult } from "./bindings/FinishResult";
import type { HistoryFilter } from "./bindings/HistoryFilter";
import type { HistoryPage } from "./bindings/HistoryPage";
import type { Period } from "./bindings/Period";
import type { PeriodComparison } from "./bindings/PeriodComparison";
import type { RestTimerAction } from "./bindings/RestTimerAction";
import type { SetInput } from "./bindings/SetInput";
import type { StartWorkout } from "./bindings/StartWorkout";
import type { TrainingSettings } from "./bindings/TrainingSettings";
import type { WeightUnit } from "./bindings/WeightUnit";
import type { WorkoutRecordEdit } from "./bindings/WorkoutRecordEdit";
import type { WorkoutView } from "./bindings/WorkoutView";
import type { DashboardView } from "./bindings/DashboardView";
import type { ExportFormat } from "./bindings/ExportFormat";
import type { ExportOutcome } from "./bindings/ExportOutcome";
import type { Report } from "./bindings/Report";
import type { ReportMeta } from "./bindings/ReportMeta";
import type { MetricTarget } from "./bindings/MetricTarget";
import type { MusclePerformance } from "./bindings/MusclePerformance";
import type { PeriodKind } from "./bindings/PeriodKind";
import type { TargetInput } from "./bindings/TargetInput";
import type { AttemptResult } from "./bindings/AttemptResult";
import type { GoalAttemptInput } from "./bindings/GoalAttemptInput";
import type { GoalCatalog } from "./bindings/GoalCatalog";
import type { GoalDetail } from "./bindings/GoalDetail";
import type { GoalDetailsInput } from "./bindings/GoalDetailsInput";
import type { GoalInput } from "./bindings/GoalInput";
import type { GoalMedia } from "./bindings/GoalMedia";
import type { GoalStatus } from "./bindings/GoalStatus";
import type { GoalSummary } from "./bindings/GoalSummary";
import type { PhaseRef } from "./bindings/PhaseRef";
import type { PlanItemInput } from "./bindings/PlanItemInput";
import type { StageInput } from "./bindings/StageInput";
import type { DecisionInput } from "./bindings/DecisionInput";
import type { RecommendationFeedback } from "./bindings/RecommendationFeedback";
import type { RecommendationSettings } from "./bindings/RecommendationSettings";
import type { RecommendationsView } from "./bindings/RecommendationsView";
import type { VolumeTarget } from "./bindings/VolumeTarget";
import type { VolumeTargetInput } from "./bindings/VolumeTargetInput";
import type { ActivityLevel } from "./bindings/ActivityLevel";
import type { FoodDay } from "./bindings/FoodDay";
import type { FoodGoal } from "./bindings/FoodGoal";
import type { FoodSetupInput } from "./bindings/FoodSetupInput";
import type { FoodState } from "./bindings/FoodState";
import type { FoodTarget } from "./bindings/FoodTarget";
import type { FoodTargetPreview } from "./bindings/FoodTargetPreview";
import type { IngredientReview } from "./bindings/IngredientReview";
import type { IngredientReviewInput } from "./bindings/IngredientReviewInput";
import type { MealOption } from "./bindings/MealOption";
import type { MealWeekResult } from "./bindings/MealWeekResult";
import type { NutritionWeek } from "./bindings/NutritionWeek";
import type { PlanMealInput } from "./bindings/PlanMealInput";
import type { PlannedMeal } from "./bindings/PlannedMeal";
import type { RecipeCard } from "./bindings/RecipeCard";
import type { RecipePreference } from "./bindings/RecipePreference";
import type { RecipeView } from "./bindings/RecipeView";
import type { ShoppingWeek } from "./bindings/ShoppingWeek";
import type { LearnState } from "./bindings/LearnState";
import type { StudyToday } from "./bindings/StudyToday";
import type { StudyBlock } from "./bindings/StudyBlock";
import type { StudyBlockInput } from "./bindings/StudyBlockInput";
import type { StudyStatus } from "./bindings/StudyStatus";
import type { StudyProposal } from "./bindings/StudyProposal";
import type { FinishStudyInput } from "./bindings/FinishStudyInput";
import type { DocumentaryPage } from "./bindings/DocumentaryPage";
import type { Catalog } from "./bindings/learn/Catalog";
import type { CardDetail } from "./bindings/learn/CardDetail";
import type { CardType } from "./bindings/learn/CardType";
import type { FormatStatus } from "./bindings/learn/FormatStatus";
import type { ItemSummary } from "./bindings/learn/ItemSummary";
import type { LessonInput } from "./bindings/learn/LessonInput";
import type { LessonRun } from "./bindings/learn/LessonRun";
import type { LessonSummary } from "./bindings/learn/LessonSummary";
import type { ModuleAdded } from "./bindings/learn/ModuleAdded";
import type { PostponeInput } from "./bindings/learn/PostponeInput";
import type { PostponeResult } from "./bindings/learn/PostponeResult";
import type { PracticeInput } from "./bindings/learn/PracticeInput";
import type { Progress } from "./bindings/learn/Progress";
import type { ReviewInput } from "./bindings/learn/ReviewInput";
import type { ReviewQueue } from "./bindings/learn/ReviewQueue";
import type { ReviewResult } from "./bindings/learn/ReviewResult";
import type { Round } from "./bindings/learn/Round";
import type { RoundInput } from "./bindings/learn/RoundInput";
import type { SaveCardInput } from "./bindings/learn/SaveCardInput";
import type { SearchQuery } from "./bindings/learn/SearchQuery";
import type { SearchResult } from "./bindings/learn/SearchResult";
import type { Settings as ReviewSettings } from "./bindings/learn/Settings";
import type { StarterPath } from "./bindings/learn/StarterPath";
import type { StudySettings } from "./bindings/learn/StudySettings";
import type { Topic } from "./bindings/learn/Topic";
import type { Verdict } from "./bindings/learn/Verdict";

/** Minutes east of UTC of the user's zone (Rust converts workout instants to local days). */
export const utcOffsetMin = () => -new Date().getTimezoneOffset();

export const api = {
  getUserProfile: () => invoke<UserProfile | null>("get_user_profile"),
  saveUserProfile: (input: UserProfileInput) => invoke<UserProfile>("save_user_profile", { input }),
  listMuscleRegions: () => invoke<AnatomyCatalog>("list_muscle_regions"),
  getMuscleSelection: () => invoke<string[]>("get_muscle_selection"),
  setMuscleSelection: (regionIds: string[]) => invoke<string[]>("set_muscle_selection", { regionIds }),
  getExerciseLibrary: () => invoke<ExerciseLibrary>("get_exercise_library"),
  searchExercises: (filters: ExerciseFilters) => invoke<string[]>("search_exercises", { filters }),
  saveCustomExercise: (id: string | null, input: CustomExerciseInput) => invoke<Exercise>("save_custom_exercise", { id, input }),
  setCustomExerciseArchived: (id: string, archived: boolean) => invoke<Exercise>("set_custom_exercise_archived", { id, archived }),
  setExerciseFavorite: (exerciseId: string, favorite: boolean) => invoke<string[]>("set_exercise_favorite", { exerciseId, favorite }),
  setMuscleExercises: (muscleId: string, entries: SelectionEntry[]) => invoke<SelectionUpdate>("set_muscle_exercises", { muscleId, entries }),
  getExerciseSelectionHistory: (muscleId: string) => invoke<SelectionPeriod[]>("get_exercise_selection_history", { muscleId }),
  previewTrainingPlan: () => invoke<GeneratedPlan>("preview_training_plan"),
  applyTrainingPlan: (today: string) => invoke<PlanOverview>("apply_training_plan", { today }),
  getPlan: () => invoke<PlanOverview>("get_plan"),
  saveRoutineVersion: (input: RoutineVersionInput) => invoke<PlanOverview>("save_routine_version", { input }),
  suggestRoutineItems: (exerciseIds: string[]) => invoke<RoutineItem[]>("suggest_routine_items", { exerciseIds }),
  getRoutineVersions: (routineId: number) => invoke<RoutineVersion[]>("get_routine_versions", { routineId }),
  createRoutine: (input: NewRoutineInput) => invoke<PlanOverview>("create_routine", { input }),
  getTrainingGuides: () => invoke<TrainingGuides>("get_training_guides"),
  addGuideRoutine: (guideId: string, routineId: string) => invoke<PlanOverview>("add_guide_routine", { guideId, routineId }),
  setRoutineArchived: (routineId: number, archived: boolean, today: string) =>
    invoke<PlanOverview>("set_routine_archived", { routineId, archived, today }),
  getWeeklyVolume: (weekStart: string) => invoke<WeeklyVolume>("get_weekly_volume", { weekStart }),
  savePlanSettings: (indirectFactor: number) => invoke<number>("save_plan_settings", { indirectFactor }),
  getCalendar: (from: string, to: string, today: string) => invoke<CalendarView>("get_calendar", { from, to, today }),
  saveWeeklyPattern: (slots: PatternSlot[], today: string) => invoke<PatternSlot[]>("save_weekly_pattern", { slots, today }),
  addCalendarEntry: (entry: NewCalendarEntry) => invoke<CalendarEntry>("add_calendar_entry", { entry }),
  updateCalendarEntry: (id: number, action: EntryAction, confirmed: boolean) =>
    invoke<EntryChangeResult>("update_calendar_entry", { id, action, confirmed }),
  /** Exercises of one session for its day only; `null` goes back to its routine. */
  saveEntryRoutine: (id: number, items: RoutineItem[] | null) => invoke<null>("save_entry_routine", { id, items }),
  deleteCalendarEntry: (id: number, confirmed: boolean) => invoke<EntryChangeResult>("delete_calendar_entry", { id, confirmed }),
  listPadelMatches: (today: string) => invoke<PadelMatch[]>("list_padel_matches", { today }),
  /** Padel of the plan as a match, also if nobody has filled it in yet. */
  getPadelMatch: (entryId: number, today: string) => invoke<PadelMatch>("get_padel_match", { entryId, today }),
  savePadelMatch: (input: PadelMatchInput, today: string) => invoke<PadelMatch>("save_padel_match", { input, today }),
  deletePadelMatch: (entryId: number) => invoke<null>("delete_padel_match", { entryId }),
  getWeek: (date: string, today: string) => invoke<WeekPlan>("get_week", { date, today }),
  saveIsland: (island: IslandInput, confirmed: boolean) => invoke<IslandChangeResult>("save_island", { island, confirmed }),
  deleteIsland: (id: number) => invoke<null>("delete_island", { id }),
  proposeWeek: (date: string, today: string, nowMin: number) => invoke<WeekProposal>("propose_week", { date, today, nowMin }),
  applyWeekProposal: (placed: ProposedSession[]) => invoke<WeekPlan>("apply_week_proposal", { placed }),
  copyWeek: (date: string) => invoke<number>("copy_week", { date }),
  saveTheme: (theme: ThemeInput) => invoke<PlanTheme>("save_theme", { theme }),
  setThemeArchived: (id: number, archived: boolean) => invoke<PlanTheme>("set_theme_archived", { id, archived }),
  // Food: its own database; every amount is calculated by the engine in Rust.
  getFoodState: () => invoke<FoodState>("get_food_state"),
  /** Copies the data of Food OS; the original is only read. */
  adoptFoodData: () => invoke<FoodState>("adopt_food_data"),
  previewFoodTarget: (goal: FoodGoal, activityLevel: ActivityLevel, energyKcal: number | null, proteinG: number | null) =>
    invoke<FoodTargetPreview>("preview_food_target", { goal, activityLevel, energyKcal, proteinG }),
  completeFoodSetup: (setup: FoodSetupInput) => invoke<FoodState>("complete_food_setup", { setup }),
  saveFoodTarget: (energyKcal: number, proteinG: number) => invoke<FoodTarget>("save_food_target", { energyKcal, proteinG }),
  listRecipes: () => invoke<RecipeCard[]>("list_recipes"),
  getRecipe: (recipeId: string, servings: number | null) => invoke<RecipeView>("get_recipe", { recipeId, mealId: null, servings }),
  /** The recipe of a planned meal, with its amounts. */
  getMealRecipe: (mealId: number) => invoke<RecipeView>("get_recipe", { recipeId: null, mealId, servings: null }),
  setRecipePreference: (recipeId: string, preference: RecipePreference | null) => invoke<null>("set_recipe_preference", { recipeId, preference }),
  listIngredientReviews: () => invoke<IngredientReview[]>("list_ingredient_reviews"),
  confirmIngredientReviews: (confirmed: IngredientReviewInput[]) => invoke<IngredientReview[]>("confirm_ingredient_reviews", { confirmed }),
  getFoodDay: (date: string) => invoke<FoodDay>("get_food_day", { date }),
  fillMealWeek: (date: string, today: string, replace: boolean) => invoke<MealWeekResult>("fill_meal_week", { date, today, replace }),
  listMealOptions: (slot: number) => invoke<MealOption[]>("list_meal_options", { slot }),
  planRecipe: (meal: PlanMealInput) => invoke<PlannedMeal>("plan_recipe", { meal }),
  moveMeal: (id: number, date: string, startMin: number) => invoke<PlannedMeal>("move_meal", { id, date, startMin }),
  updateMeal: (id: number, change: { servings?: number; skipped?: boolean }) =>
    invoke<PlannedMeal>("update_meal", { id, servings: change.servings ?? null, skipped: change.skipped ?? null }),
  removeMeal: (id: number) => invoke<null>("remove_meal", { id }),
  /** Brings back a meal that was just removed, exactly as it was. */
  restoreMeal: (id: number) => invoke<PlannedMeal>("restore_meal", { id }),
  logMeal: (id: number) => invoke<PlannedMeal>("log_meal", { id }),
  undoMealLog: (id: number) => invoke<PlannedMeal>("undo_meal_log", { id }),
  getShoppingList: (date: string) => invoke<ShoppingWeek>("get_shopping_list", { date }),
  setShoppingItem: (id: number, change: { checked?: boolean; removed?: boolean }) =>
    invoke<null>("set_shopping_item", { id, checked: change.checked ?? null, removed: change.removed ?? null }),
  addShoppingItem: (date: string, name: string) => invoke<ShoppingWeek>("add_shopping_item", { date, name }),
  getShoppingText: (date: string) => invoke<string>("get_shopping_text", { date }),
  getNutritionWeek: (date: string) => invoke<NutritionWeek>("get_nutrition_week", { date }),
  getActiveWorkout: () => invoke<WorkoutView | null>("get_active_workout"),
  getWorkout: (id: number) => invoke<WorkoutView>("get_workout", { id }),
  startWorkout: (input: StartWorkout, today: string) => invoke<WorkoutView>("start_workout", { input, today }),
  saveWorkoutSet: (setId: number, input: SetInput) => invoke<WorkoutView>("save_workout_set", { setId, input }),
  completeWorkoutSet: (setId: number, input: SetInput) => invoke<WorkoutView>("complete_workout_set", { setId, input }),
  deleteWorkoutSet: (setId: number) => invoke<WorkoutView>("delete_workout_set", { setId }),
  addWorkoutSet: (workoutExerciseId: number) => invoke<WorkoutView>("add_workout_set", { workoutExerciseId }),
  substituteWorkoutExercise: (workoutExerciseId: number, exerciseId: string) =>
    invoke<WorkoutView>("substitute_workout_exercise", { workoutExerciseId, exerciseId }),
  skipWorkoutExercise: (workoutExerciseId: number, skipped: boolean) => invoke<WorkoutView>("skip_workout_exercise", { workoutExerciseId, skipped }),
  addWorkoutExercise: (exerciseId: string) => invoke<WorkoutView>("add_workout_exercise", { exerciseId }),
  reorderWorkoutExercises: (order: number[]) => invoke<WorkoutView>("reorder_workout_exercises", { order }),
  controlRestTimer: (action: RestTimerAction) => invoke<WorkoutView>("control_rest_timer", { action }),
  setWorkoutNote: (note: string | null) => invoke<WorkoutView>("set_workout_note", { note }),
  finishWorkout: (confirmed: boolean) => invoke<FinishResult>("finish_workout", { confirmed }),
  cancelWorkout: () => invoke<number>("cancel_workout"),
  decideProgression: (workoutExerciseId: number, decision: DecisionKind, load: number | null, unit: WeightUnit, repsTarget: number[]) =>
    invoke<WorkoutView>("decide_progression", { workoutExerciseId, decision, load, unit, repsTarget }),
  listWorkoutHistory: (filter: HistoryFilter) => invoke<HistoryPage>("list_workout_history", { filter }),
  updateWorkoutRecord: (id: number, edit: WorkoutRecordEdit) => invoke<WorkoutView>("update_workout_record", { id, edit }),
  deleteWorkoutRecord: (id: number) => invoke<null>("delete_workout_record", { id }),
  getExerciseProgress: (exerciseId: string, period: Period | null) => invoke<ExerciseProgress>("get_exercise_progress", { exerciseId, period }),
  compareExercisePeriods: (exerciseId: string, first: Period, second: Period) =>
    invoke<PeriodComparison>("compare_exercise_periods", { exerciseId, first, second }),
  listExerciseMarks: (exerciseId: string | null) => invoke<ExerciseMarks[]>("list_exercise_marks", { exerciseId }),
  saveExerciseMark: (markId: number | null, input: MarkInput) => invoke<ExerciseMark>("save_exercise_mark", { markId, input }),
  deleteExerciseMark: (markId: number) => invoke<null>("delete_exercise_mark", { markId }),
  getAppPreferences: () => invoke<AppPreferences>("get_app_preferences"),
  saveAppPreferences: (input: AppPreferences) => invoke<AppPreferences>("save_app_preferences", { input }),
  getTutorialUrl: (exerciseId: string, youtubeId: string) =>
    invoke<string>("get_tutorial_url", { exerciseId, youtubeId }),
  openTutorialInBrowser: (exerciseId: string, youtubeId: string) =>
    invoke<void>("open_tutorial_in_browser", { exerciseId, youtubeId }),
  getTrainingSettings: () => invoke<TrainingSettings>("get_training_settings"),
  saveTrainingSettings: (settings: TrainingSettings) => invoke<TrainingSettings>("save_training_settings", { settings }),
  getAssessmentLibrary: () => invoke<AssessmentLibrary>("get_assessment_library"),
  saveCustomMetric: (id: string | null, input: CustomMetricInput) => invoke<CustomMetric>("save_custom_metric", { id, input }),
  setCustomMetricArchived: (id: string, archived: boolean) => invoke<CustomMetric>("set_custom_metric_archived", { id, archived }),
  submitReadinessCheck: (today: string, flagged: ReadinessItem[]) => invoke<ReadinessCheck>("submit_readiness_check", { today, flagged }),
  getReadinessCheck: (today: string) => invoke<ReadinessCheck | null>("get_readiness_check", { today }),
  recordAssessmentResult: (input: ResultInput, today: string, supersedes: number | null) =>
    invoke<RecordOutcome>("record_assessment_result", { input, today, supersedes }),
  getMetricHistory: (metricId: string) => invoke<MetricHistory>("get_metric_history", { metricId }),
  getMeasurementComparison: (measurementId: number) => invoke<SideComparison[]>("get_measurement_comparison", { measurementId }),
  compareAssessmentMonths: (monthA: string, monthB: string) => invoke<MonthComparison>("compare_assessment_months", { monthA, monthB }),
  getDashboard: (period: PeriodKind, comparePrevious: boolean, today: string) =>
    invoke<DashboardView>("get_dashboard", { period, comparePrevious, today, utcOffsetMin: utcOffsetMin() }),
  getMusclePerformance: (muscleId: string, period: PeriodKind, today: string) =>
    invoke<MusclePerformance>("get_muscle_performance", { muscleId, period, today, utcOffsetMin: utcOffsetMin() }),
  saveMetricTarget: (input: TargetInput, today: string) => invoke<MetricTarget>("save_metric_target", { input, today }),
  archiveMetricTarget: (targetId: number) => invoke<null>("archive_metric_target", { targetId }),
  getGoalCatalog: () => invoke<GoalCatalog>("get_goal_catalog"),
  listGoals: (today: string) => invoke<GoalSummary[]>("list_goals", { today, utcOffsetMin: utcOffsetMin() }),
  getGoal: (goalId: number, today: string) => invoke<GoalDetail>("get_goal", { goalId, today, utcOffsetMin: utcOffsetMin() }),
  createGoal: (input: GoalInput, today: string) => invoke<GoalDetail>("create_goal", { input, today, utcOffsetMin: utcOffsetMin() }),
  updateGoal: (goalId: number, input: GoalDetailsInput, today: string) =>
    invoke<GoalDetail>("update_goal", { goalId, input, today, utcOffsetMin: utcOffsetMin() }),
  setGoalStages: (goalId: number, stages: StageInput[], today: string) =>
    invoke<GoalDetail>("set_goal_stages", { goalId, stages, today, utcOffsetMin: utcOffsetMin() }),
  setGoalPhasePlan: (goalId: number, phase: PhaseRef, items: PlanItemInput[], today: string) =>
    invoke<GoalDetail>("set_goal_phase_plan", { goalId, phase, items, today, utcOffsetMin: utcOffsetMin() }),
  resetGoalPhasePlan: (goalId: number, phase: PhaseRef, today: string) =>
    invoke<GoalDetail>("reset_goal_phase_plan", { goalId, phase, today, utcOffsetMin: utcOffsetMin() }),
  setGoalMilestones: (goalId: number, values: number[], today: string) =>
    invoke<GoalDetail>("set_goal_milestones", { goalId, values, today, utcOffsetMin: utcOffsetMin() }),
  setGoalStatus: (goalId: number, status: GoalStatus, today: string) =>
    invoke<GoalDetail>("set_goal_status", { goalId, status, today, utcOffsetMin: utcOffsetMin() }),
  setStageReached: (goalId: number, stageId: number, reached: boolean, today: string) =>
    invoke<GoalDetail>("set_stage_reached", { goalId, stageId, reached, today, utcOffsetMin: utcOffsetMin() }),
  recordGoalAttempt: (input: GoalAttemptInput, today: string) =>
    invoke<AttemptResult>("record_goal_attempt", { input, today, utcOffsetMin: utcOffsetMin() }),
  deleteGoalAttempt: (attemptId: number, today: string) =>
    invoke<GoalDetail>("delete_goal_attempt", { attemptId, today, utcOffsetMin: utcOffsetMin() }),
  /** Opens the native file dialog in Rust; null when cancelled. */
  attachGoalMedia: (attemptId: number) => invoke<GoalMedia | null>("attach_goal_media", { attemptId }),
  deleteGoalMedia: (mediaId: number, today: string) =>
    invoke<GoalDetail>("delete_goal_media", { mediaId, today, utcOffsetMin: utcOffsetMin() }),
  // Reports: an immutable snapshot is stored when generated; reads never recompute.
  generateMonthlyReport: (month: string, today: string) =>
    invoke<ReportMeta>("generate_monthly_report", { month, today, utcOffsetMin: utcOffsetMin() }),
  generateAnnualReport: (year: number, today: string) =>
    invoke<ReportMeta>("generate_annual_report", { year, today, utcOffsetMin: utcOffsetMin() }),
  listReports: () => invoke<ReportMeta[]>("list_reports"),
  getReport: (reportId: number) => invoke<Report>("get_report", { reportId }),
  deleteReport: (reportId: number) => invoke<null>("delete_report", { reportId }),
  /** Opens the save dialog in Rust; the WebView only learns the file name. */
  exportReport: (reportId: number, format: ExportFormat) => invoke<ExportOutcome>("export_report", { reportId, format }),
  // Recommendations: computed in Rust on demand; deciding only records the decision.
  getRecommendations: (today: string) =>
    invoke<RecommendationsView>("get_recommendations", { today, utcOffsetMin: utcOffsetMin() }),
  decideRecommendation: (input: DecisionInput, today: string) =>
    invoke<RecommendationsView>("decide_recommendation", { input, today, utcOffsetMin: utcOffsetMin() }),
  getRecommendationFeedback: (page: number) => invoke<RecommendationFeedback>("get_recommendation_feedback", { page }),
  saveRecommendationSettings: (settings: RecommendationSettings) =>
    invoke<RecommendationSettings>("save_recommendation_settings", { settings }),
  saveVolumeTargets: (targets: VolumeTargetInput[]) => invoke<VolumeTarget[]>("save_volume_targets", { targets }),
  // Imports: the file is chosen in a native dialog opened by Rust; the WebView only gets a token.
  /** Opens the file dialog in Rust and analyzes the file; null when cancelled. */
  pickImportFile: () => invoke<ImportAnalysis | null>("pick_import_file", { utcOffsetMin: utcOffsetMin() }),
  setImportMapping: (token: string, mapping: Mapping) =>
    invoke<ImportAnalysis>("set_import_mapping", { token, mapping, utcOffsetMin: utcOffsetMin() }),
  checkImportDuplicates: (token: string) => invoke<DuplicateReport>("check_import_duplicates", { token }),
  confirmImport: (token: string, input: ConfirmInput) => invoke<ImportResult>("confirm_import", { token, input }),
  cancelImport: () => invoke<null>("cancel_import"),
  listImportBatches: () => invoke<BatchMeta[]>("list_import_batches"),
  deleteImportBatch: (batchId: number) => invoke<boolean>("delete_import_batch", { batchId }),
  getImportedSeries: (kind: DataKind, limit?: number) => invoke<SeriesView>("get_imported_series", { kind, limit: limit ?? null }),
  listImportedActivities: (limit?: number) => invoke<ActivityView[]>("list_imported_activities", { limit: limit ?? null }),
  listImportedSleep: (limit?: number) => invoke<SleepNightView[]>("list_imported_sleep", { limit: limit ?? null }),
  getImportedComparison: (metric: ComparisonMetric) => invoke<ComparisonView>("get_imported_comparison", { metric }),
  listIntegrations: () => invoke<IntegrationInfo[]>("list_integrations"),
  // Calendar of the Mac. Rust talks to it; no account nor network here.
  getCalendarSync: () => invoke<CalendarSyncState>("get_calendar_sync"),
  connectCalendar: () => invoke<CalendarSyncState>("connect_calendar"),
  saveCalendarSync: (settings: CalendarSyncInput) => invoke<CalendarSyncState>("save_calendar_sync", { settings }),
  /** Without `force` it does nothing when neither side has changed. */
  syncCalendar: (today: string, force: boolean) => invoke<SyncReport>("sync_calendar", { today, force }),
  resolveCalendarPause: (answer: PauseAnswer, today: string) => invoke<SyncReport>("resolve_calendar_pause", { answer, today }),
  disconnectCalendar: (removeEvents: boolean) => invoke<CalendarSyncState>("disconnect_calendar", { removeEvents }),
  // A copy of everything. Rust opens the dialogs and never says where the files are.
  getFullCopies: () => invoke<FullCopies>("get_full_copies"),
  saveFullCopy: (media: boolean, today: string) => invoke<SavedCopy | null>("save_full_copy", { media, today }),
  pickFullCopy: () => invoke<FullCopyChoice | null>("pick_full_copy"),
  openFullCopy: (name: string) => invoke<FullCopyChoice>("open_full_copy", { name }),
  deleteFullCopy: (name: string) => invoke<FullCopies>("delete_full_copy", { name }),
  restoreFullCopy: (choice: number, word: string) => invoke<RestoredCopy>("restore_full_copy", { choice, word }),
  // Aprender: study path, sessions, practice, library and documentaries. Every answer is checked
  // and scheduled in Rust.
  getLearnState: () => invoke<LearnState>("learn_get_state"),
  /** Copies the data of Learn OS found on this computer; the original is never written. */
  adoptLearnData: () => invoke<LearnState>("learn_adopt_data"),
  completeLearnSetup: (input: StudySettings) => invoke<LearnState>("learn_complete_setup", { input }),
  saveLearnProfile: (input: StudySettings) => invoke<LearnState>("learn_save_profile", { input }),
  createLearnDomain: (name: string) => invoke<LearnState>("learn_create_domain", { name }),
  getReviewSettings: () => invoke<ReviewSettings>("learn_get_review_settings"),
  saveReviewSettings: (input: ReviewSettings) => invoke<ReviewSettings>("learn_save_review_settings", { input }),
  getLearnPath: () => invoke<StarterPath>("learn_get_path"),
  getTopic: (domainId: string, moduleKey: string) => invoke<Topic>("learn_get_topic", { domainId, moduleKey }),
  addTopic: (domainId: string, moduleKey: string) => invoke<ModuleAdded>("learn_add_topic", { domainId, moduleKey }),
  addAllTopics: () => invoke<ModuleAdded>("learn_add_all_topics"),
  getStudyToday: () => invoke<StudyToday>("learn_get_today", { utcOffsetMinutes: utcOffsetMin() }),
  startStudy: (input: Omit<LessonInput, "utcOffsetMinutes">) =>
    invoke<LessonRun>("learn_start_session", { input: { ...input, utcOffsetMinutes: utcOffsetMin() } satisfies LessonInput }),
  finishStudy: (input: Omit<FinishStudyInput, "utc_offset_minutes">) =>
    invoke<LessonSummary>("learn_finish_session", { input: { ...input, utc_offset_minutes: utcOffsetMin() } satisfies FinishStudyInput }),
  checkAnswer: (itemId: number, accepted: string[], given: string) => invoke<Verdict>("learn_check_answer", { itemId, accepted, given }),
  recordReview: (input: Omit<ReviewInput, "utcOffsetMinutes">) =>
    invoke<ReviewResult>("learn_record_review", { input: { ...input, utcOffsetMinutes: utcOffsetMin() } satisfies ReviewInput }),
  correctReview: (reviewId: number, rating: number) => invoke<ReviewResult>("learn_correct_review", { reviewId, rating }),
  recordPractice: (input: PracticeInput) => invoke<number>("learn_record_practice", { input }),
  listFormats: () => invoke<FormatStatus[]>("learn_list_formats"),
  composeRound: (input: RoundInput) => invoke<Round>("learn_compose_round", { input }),
  getReviewQueue: (domainId: string | null = null) => invoke<ReviewQueue>("learn_get_review_queue", { domainId, utcOffsetMinutes: utcOffsetMin() }),
  postponeReviews: (input: Omit<PostponeInput, "utcOffsetMinutes">) =>
    invoke<PostponeResult>("learn_postpone_reviews", { input: { ...input, utcOffsetMinutes: utcOffsetMin() } satisfies PostponeInput }),
  searchCards: (query: SearchQuery) => invoke<SearchResult>("learn_search_cards", { query }),
  getCard: (id: number) => invoke<CardDetail>("learn_get_card", { id }),
  listCardTypes: () => invoke<CardType[]>("learn_list_card_types"),
  saveCard: (input: SaveCardInput) => invoke<CardDetail>("learn_save_card", { input }),
  restoreCardVersion: (id: number, versionNo: number, expectedVersion: number) =>
    invoke<CardDetail>("learn_restore_card_version", { id, versionNo, expectedVersion }),
  setCardArchived: (id: number, archived: boolean) => invoke<CardDetail>("learn_set_card_archived", { id, archived }),
  setCardFavorite: (id: number, favorite: boolean) => invoke<ItemSummary>("learn_set_card_favorite", { id, favorite }),
  listDocumentaries: () => invoke<Catalog>("learn_list_documentaries"),
  /** Page of the app itself that plays the film; nothing is requested until it is shown. */
  getDocumentaryPlayer: (key: string) => invoke<string>("learn_get_documentary_player", { key }),
  openDocumentaryPage: (key: string, page: DocumentaryPage) => invoke<null>("learn_open_documentary_page", { key, page }),
  getLearnProgress: () => invoke<Progress>("learn_get_progress"),
  proposeStudyWeek: (date: string, today: string, nowMin: number) =>
    invoke<StudyProposal>("learn_propose_week", { date, today, nowMin, utcOffsetMinutes: utcOffsetMin() }),
  saveStudyBlock: (input: StudyBlockInput) => invoke<StudyBlock>("learn_save_block", { input }),
  setStudyStatus: (id: number, status: StudyStatus) => invoke<StudyBlock>("learn_set_block_status", { id, status }),
};

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e;
}

export function errorMessage(e: unknown): string {
  return isAppError(e) ? e.message : "Ha ocurrido un error inesperado.";
}
