// Typed wrappers around the Tauri commands. The WebView has no other way to reach data.
import { invoke } from "@tauri-apps/api/core";
import type { AnatomyCatalog } from "./bindings/AnatomyCatalog";
import type { AppError } from "./bindings/AppError";
import type { CustomExerciseInput } from "./bindings/CustomExerciseInput";
import type { Exercise } from "./bindings/Exercise";
import type { ExerciseFilters } from "./bindings/ExerciseFilters";
import type { ExerciseLibrary } from "./bindings/ExerciseLibrary";
import type { SelectionEntry } from "./bindings/SelectionEntry";
import type { SelectionPeriod } from "./bindings/SelectionPeriod";
import type { SelectionUpdate } from "./bindings/SelectionUpdate";
import type { UserProfile } from "./bindings/UserProfile";
import type { UserProfileInput } from "./bindings/UserProfileInput";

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
};

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e;
}

export function errorMessage(e: unknown): string {
  return isAppError(e) ? e.message : "Ha ocurrido un error inesperado.";
}
