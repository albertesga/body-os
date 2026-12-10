// Typed wrappers around the Tauri commands. The WebView has no other way to reach data.
import { invoke } from "@tauri-apps/api/core";
import type { AnatomyCatalog } from "./bindings/AnatomyCatalog";
import type { AppError } from "./bindings/AppError";
import type { UserProfile } from "./bindings/UserProfile";
import type { UserProfileInput } from "./bindings/UserProfileInput";

export const api = {
  getUserProfile: () => invoke<UserProfile | null>("get_user_profile"),
  saveUserProfile: (input: UserProfileInput) => invoke<UserProfile>("save_user_profile", { input }),
  listMuscleRegions: () => invoke<AnatomyCatalog>("list_muscle_regions"),
  getMuscleSelection: () => invoke<string[]>("get_muscle_selection"),
  setMuscleSelection: (regionIds: string[]) => invoke<string[]>("set_muscle_selection", { regionIds }),
};

export function isAppError(e: unknown): e is AppError {
  return typeof e === "object" && e !== null && "kind" in e && "message" in e;
}

export function errorMessage(e: unknown): string {
  return isAppError(e) ? e.message : "Ha ocurrido un error inesperado.";
}
