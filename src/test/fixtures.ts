import { mockIPC } from "@tauri-apps/api/mocks";
import catalogJson from "../../data/anatomy/regions.json";
import type { AnatomyCatalog } from "../ipc/bindings/AnatomyCatalog";
import type { UserProfile } from "../ipc/bindings/UserProfile";

export const CATALOG = catalogJson as unknown as AnatomyCatalog;

export const PROFILE: UserProfile = {
  display_name: "Alex",
  age_years: 34,
  age_recorded_at: "2026-12-10T08:00:00Z",
  sex: null,
  height_m: 1.78,
  body_mass_kg: 74.5,
  waist_circumference_m: 0.82,
  training_experience: "intermediate",
  equipment: ["dumbbell", "band", "pull-up-bar"],
  goals: ["strength", "hypertrophy", "mobility"],
  primary_goal: "hypertrophy",
  available_days: ["monday", "wednesday", "friday"],
  preferred_session_duration_s: 3600,
  max_session_duration_s: 5400,
  onboarding_completed_at: "2026-12-10T08:00:00Z",
  created_at: "2026-12-10T08:00:00Z",
  updated_at: "2026-12-10T08:00:00Z",
};

type Call = { cmd: string; args: Record<string, unknown> };

/**
 * In-memory fake of the Rust backend for UI tests. `overrides` can replace any
 * command (throwing to simulate an error).
 */
export function mockBackend(init: { profile?: UserProfile | null; selection?: string[] } = {}, overrides: Record<string, (args: Record<string, unknown>) => unknown> = {}) {
  const state = { profile: init.profile ?? null, selection: [...(init.selection ?? [])] };
  const calls: Call[] = [];
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    if (overrides[cmd]) return overrides[cmd](a);
    switch (cmd) {
      case "get_user_profile":
        return state.profile;
      case "save_user_profile":
        state.profile = { ...PROFILE, ...(a.input as object) } as UserProfile;
        return state.profile;
      case "list_muscle_regions":
        return CATALOG;
      case "get_muscle_selection":
        return state.selection;
      case "set_muscle_selection":
        state.selection = [...(a.regionIds as string[])].sort();
        return state.selection;
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  });
  return { state, calls, callsTo: (cmd: string) => calls.filter((c) => c.cmd === cmd) };
}
