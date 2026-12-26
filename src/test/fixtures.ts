import { mockIPC } from "@tauri-apps/api/mocks";
import catalogJson from "../../data/anatomy/regions.json";
import type { AnatomyCatalog } from "../ipc/bindings/AnatomyCatalog";
import exercisesJson from "../../data/exercises/catalog.json";
import type { ActiveSelection } from "../ipc/bindings/ActiveSelection";
import type { CustomExerciseInput } from "../ipc/bindings/CustomExerciseInput";
import type { Exercise } from "../ipc/bindings/Exercise";
import type { ExerciseCatalog } from "../ipc/bindings/ExerciseCatalog";
import type { ExerciseFilters } from "../ipc/bindings/ExerciseFilters";
import type { ExerciseLibrary } from "../ipc/bindings/ExerciseLibrary";
import type { FlexibilityDose } from "../ipc/bindings/FlexibilityDose";
import type { MuscleCoverage } from "../ipc/bindings/MuscleCoverage";
import type { SelectionEntry } from "../ipc/bindings/SelectionEntry";
import type { SelectionPeriod } from "../ipc/bindings/SelectionPeriod";
import type { UserProfile } from "../ipc/bindings/UserProfile";
import { NEEDS_SETUP } from "./foodFixtures";
import { LEARN_NEEDS_SETUP } from "./learnFixtures";
import { mockMarks } from "./marksFixtures";

export const CATALOG = catalogJson as unknown as AnatomyCatalog;

export const EXERCISES = exercisesJson as unknown as ExerciseCatalog;

/** Same amounts as `flexibility_doses` in Rust; the texts are shortened. */
export const FLEXIBILITY_DOSES: FlexibilityDose[] = [
  {
    role: "strength",
    sets: { min: 3, max: 3 },
    reps: { min: 8, max: 8 },
    duration_s: null,
    days_per_week: { min: 2, max: 3 },
    rest_s: 90,
    rir: { min: 2, max: 3 },
    notes: ["Baja en unos 3 segundos y llega hasta donde controles, sin dolor.", "Gana primero recorrido y después peso."],
    bases: [
      { field: "reps", text: "8 repeticiones, como en un ensayo con 6 personas por grupo", verified: true },
      { field: "rir", text: "Punto de partida de la app, sin referencia verificada", verified: false },
    ],
  },
  {
    role: "stretch",
    sets: { min: 3, max: 4 },
    reps: null,
    duration_s: { min: 45, max: 60 },
    days_per_week: { min: 3, max: 3 },
    rest_s: 15,
    rir: null,
    notes: ["Tensión clara, nunca dolor: no hace falta apretar más para ganar."],
    bases: [{ field: "duration_s", text: "Con las semanas, no se ve una mejora clara mayor a partir de unos 10 minutos por músculo a la semana", verified: true }],
  },
  {
    role: "mobility",
    sets: { min: 2, max: 2 },
    reps: { min: 8, max: 8 },
    duration_s: null,
    days_per_week: { min: 2, max: 3 },
    rest_s: 15,
    rir: null,
    notes: ["Lento y con una pausa de 2 segundos al final de cada repetición."],
    bases: [{ field: "sets", text: "Punto de partida de la app, sin referencia verificada", verified: false }],
  },
];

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
export function mockBackend(
  init: { profile?: UserProfile | null; selection?: string[]; exerciseSelection?: ActiveSelection[]; favorites?: string[]; custom?: Exercise[] } = {},
  overrides: Record<string, (args: Record<string, unknown>) => unknown> = {}) {
  const state = {
    profile: init.profile ?? null,
    selection: [...(init.selection ?? [])],
    exerciseSelection: [...(init.exerciseSelection ?? [])],
    history: [] as (SelectionPeriod & { muscle_id: string })[],
    favorites: [...(init.favorites ?? [])],
    custom: [...(init.custom ?? [])],
    clock: 0,
  };
  const exercisesById = () => new Map([...EXERCISES.exercises, ...state.custom].map((e) => [e.id, e]));
  const coverage = (): MuscleCoverage[] => {
    const level = new Map<string, MuscleCoverage["coverage"]>(CATALOG.regions.map((r) => [r.muscle_id, "none"]));
    const byId = exercisesById();
    for (const s of state.exerciseSelection) {
      for (const m of byId.get(s.exercise_id)?.muscles ?? []) {
        if (m.participation === "primary") level.set(m.muscle_id, "covered");
        else if (m.participation === "secondary" && level.get(m.muscle_id) === "none") level.set(m.muscle_id, "secondary-only");
      }
    }
    return [...level].map(([muscle_id, c]) => ({ muscle_id, coverage: c }));
  };
  const library = (): ExerciseLibrary => ({
    catalog_version: EXERCISES.version,
    sources: EXERCISES.sources,
    exercises: [...EXERCISES.exercises, ...state.custom],
    favorites: [...state.favorites],
    selection: [...state.exerciseSelection],
    coverage: coverage(),
    prescriptions: (["compound-free", "compound", "isolation", "isometric", "mobility", "plyometric"] as const).map((kind) => ({
      kind,
      goal: "hypertrophy",
      sets: { min: 2, max: 4 },
      reps: kind === "isometric" ? null : { min: 6, max: 15 },
      duration_s: ["isometric", "mobility", "plyometric"].includes(kind) ? { min: 20, max: 60 } : null,
      rir: ["isometric", "mobility", "plyometric"].includes(kind) ? null : { min: 0, max: 3 },
      notes: ["Valores orientativos: puedes ajustarlos a tu criterio.", ...(kind === "mobility" ? ["Busca tensión suave, nunca dolor."] : kind === "plyometric" ? ["Para la serie en cuanto saltes menos."] : ["Llegar al fallo muscular es opcional."])],
      bases: [
        { field: "sets", text: "ACSM 2026", verified: true },
        { field: "reps", text: "Heurística de práctica profesional", verified: false },
      ],
    })),
    flexibility_doses: FLEXIBILITY_DOSES,
    primary_goal: "hypertrophy",
  });
  const norm = (t: string) => t.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
  const calls: Call[] = [];
  const marks = mockMarks().handlers;
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    if (overrides[cmd]) return overrides[cmd](a);
    if (marks[cmd]) return marks[cmd](a);
    switch (cmd) {
      case "get_training_settings":
        return { weight_unit: "kg", equipment_increments: [], exercise_increments: [] };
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
      case "get_exercise_library":
        return library();
      case "search_exercises": {
        const f = a.filters as ExerciseFilters;
        const q = f.query ? norm(f.query) : "";
        return library()
          .exercises.filter((e) => !e.archived && !e.deprecated)
          .filter((e) => !q || norm(e.name.es).includes(q) || norm(e.name.en).includes(q))
          .filter((e) => !f.muscle_id || e.muscles.some((m) => m.muscle_id === f.muscle_id && m.participation !== "stabilizer" && (!f.participation || m.participation === f.participation)))
          .filter((e) => !f.pattern || e.pattern === f.pattern)
          .filter((e) => !f.equipment || e.equipment.some((s) => s.includes(f.equipment!)))
          .filter((e) => !f.level || e.level === f.level)
          .filter((e) => !f.favorites_only || state.favorites.includes(e.id))
          .filter((e) => !f.custom_only || e.origin === "custom")
          .filter((e) => (!f.flexibility_only && !f.flexibility_zone) || (e.flexibility && (!f.flexibility_zone || e.flexibility.zones.includes(f.flexibility_zone))))
          .sort((x, y) => x.name.es.localeCompare(y.name.es, "es"))
          .map((e) => e.id);
      }
      case "set_exercise_favorite": {
        const id = a.exerciseId as string;
        state.favorites = a.favorite ? [...new Set([...state.favorites, id])] : state.favorites.filter((x) => x !== id);
        return state.favorites;
      }
      case "save_custom_exercise": {
        const input = a.input as CustomExerciseInput;
        if (!input.name.trim()) throw { kind: "validation", field: "name", message: "Escribe un nombre." };
        if (!input.muscles.some((m) => m.participation === "primary")) throw { kind: "validation", field: "muscles", message: "Elige al menos un músculo principal." };
        const id = (a.id as string | null) ?? `custom-${++state.clock}`;
        const ex: Exercise = {
          id, origin: "custom", name: { es: input.name.trim(), en: input.name.trim() }, pattern: input.pattern, equipment: [input.equipment],
          laterality: "bilateral", load_type: "external", level: input.level, tracking: ["load_kg", "reps", "rir"], prescription_kind: input.prescription_kind,
          muscles: input.muscles.map((m) => ({ ...m })), description: input.notes ?? "", technique: [], requirements: [],
          progressions: [], regressions: [], variants: [], source: null,
        };
        state.custom = [...state.custom.filter((c) => c.id !== id), ex];
        return ex;
      }
      case "set_custom_exercise_archived": {
        state.custom = state.custom.map((c) => (c.id === a.id ? { ...c, archived: a.archived as boolean } : c));
        return state.custom.find((c) => c.id === a.id);
      }
      case "set_muscle_exercises": {
        const muscle = a.muscleId as string;
        const entries = a.entries as SelectionEntry[];
        const now = `2026-12-10T10:00:0${state.clock++ % 10}Z`;
        for (const old of state.exerciseSelection.filter((s) => s.muscle_id === muscle)) {
          const same = entries.some((e) => e.exercise_id === old.exercise_id && e.role === old.role && e.alternative_for === old.alternative_for);
          if (!same) state.history.push({ muscle_id: muscle, exercise_id: old.exercise_id, role: old.role, alternative_for: old.alternative_for, started_at: old.started_at, ended_at: now });
        }
        const keep = state.exerciseSelection.filter((s) => s.muscle_id === muscle && entries.some((e) => e.exercise_id === s.exercise_id && e.role === s.role && e.alternative_for === s.alternative_for));
        const added = entries
          .filter((e) => !keep.some((k) => k.exercise_id === e.exercise_id))
          .map((e) => ({ muscle_id: muscle, exercise_id: e.exercise_id, role: e.role, alternative_for: e.alternative_for, started_at: now }));
        state.exerciseSelection = [...state.exerciseSelection.filter((s) => s.muscle_id !== muscle), ...keep, ...added];
        return { selection: state.exerciseSelection, coverage: coverage() };
      }
      case "get_exercise_selection_history": {
        const muscle = a.muscleId as string;
        const current = state.exerciseSelection.filter((s) => s.muscle_id === muscle).map((s) => ({ ...s, ended_at: null }));
        return [...current, ...state.history.filter((h) => h.muscle_id === muscle)];
      }
      case "get_food_state":
        return NEEDS_SETUP;
      case "learn_get_state":
        return LEARN_NEEDS_SETUP;
      default:
        throw new Error(`unexpected command ${cmd}`);
    }
  });
  return { state, calls, callsTo: (cmd: string) => calls.filter((c) => c.cmd === cmd) };
}
