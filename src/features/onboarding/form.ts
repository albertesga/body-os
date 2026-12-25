// Onboarding form state and its conversion to the IPC payload (SI units).
import type { EquipmentId } from "../../ipc/bindings/EquipmentId";
import type { GoalId } from "../../ipc/bindings/GoalId";
import type { Sex } from "../../ipc/bindings/Sex";
import type { TrainingExperience } from "../../ipc/bindings/TrainingExperience";
import type { UserProfile } from "../../ipc/bindings/UserProfile";
import type { UserProfileInput } from "../../ipc/bindings/UserProfileInput";
import type { Weekday } from "../../ipc/bindings/Weekday";
import { LIMITS } from "./limits";

export type StepId = "profile" | "equipment" | "goals" | "availability";

/** `title` names the section in Settings; `question` is what the setup asks. */
export const STEPS: { id: StepId; title: string; question: string; subtitle: string }[] = [
  { id: "profile", title: "Perfil", question: "¿Quién eres?", subtitle: "Plan OS reúne tu entrenamiento, tus comidas y lo que estudias. Empezamos por lo básico y por tu plan de entrenamiento; Comida y Aprender los pones en marcha después, cuando quieras." },
  { id: "equipment", title: "Equipamiento", question: "¿Con qué puedes entrenar?", subtitle: "Marca todo lo que tienes a mano." },
  { id: "goals", title: "Objetivos", question: "¿Qué quieres conseguir?", subtitle: "Elige uno o varios." },
  { id: "availability", title: "Disponibilidad", question: "¿Qué días puedes entrenar?", subtitle: "Repartiremos tus sesiones entre ellos." },
];

/** What the inputs hold: text as typed (cm, kg, minutes), lists as ids. */
export type ProfileForm = {
  displayName: string;
  age: string;
  sex: Sex | "";
  heightCm: string;
  weightKg: string;
  waistCm: string;
  experience: TrainingExperience | "";
  equipment: EquipmentId[];
  goals: GoalId[];
  primaryGoal: GoalId | "";
  days: Weekday[];
  preferredMin: string;
  maxMin: string;
};

export type FieldErrors = Partial<Record<keyof ProfileForm, string>>;

export function emptyForm(): ProfileForm {
  return {
    displayName: "",
    age: "",
    sex: "",
    heightCm: "",
    weightKg: "",
    waistCm: "",
    experience: "",
    equipment: [],
    goals: [],
    primaryGoal: "",
    days: [],
    preferredMin: "60",
    maxMin: "90",
  };
}

const round = (v: number, decimals: number) => {
  const f = 10 ** decimals;
  return Math.round(v * f) / f;
};
const fmt = (v: number) => String(v).replace(".", ",");

export function formFromProfile(p: UserProfile): ProfileForm {
  return {
    displayName: p.display_name,
    age: String(p.age_years),
    sex: p.sex ?? "",
    heightCm: fmt(round(p.height_m * 100, 1)),
    weightKg: fmt(p.body_mass_kg),
    waistCm: p.waist_circumference_m === null ? "" : fmt(round(p.waist_circumference_m * 100, 1)),
    experience: p.training_experience,
    equipment: [...p.equipment],
    goals: [...p.goals],
    primaryGoal: p.primary_goal,
    days: [...p.available_days],
    preferredMin: String(Math.round(p.preferred_session_duration_s / 60)),
    maxMin: String(Math.round(p.max_session_duration_s / 60)),
  };
}

/** Parses "74,5" or "74.5". Empty or malformed text gives NaN. */
export function parseDecimal(text: string): number {
  const t = text.trim().replace(",", ".");
  if (!/^\d+(\.\d+)?$/.test(t)) return Number.NaN;
  return Number(t);
}

function checkRange(v: number, min: number, max: number) {
  return Number.isFinite(v) && v >= min && v <= max;
}

/** Same rules as Rust, per step, keyed by form field. */
export function validateStep(step: StepId, f: ProfileForm): FieldErrors {
  const e: FieldErrors = {};
  const L = LIMITS;
  if (step === "profile") {
    const name = f.displayName.trim();
    if (!name) e.displayName = "El nombre es obligatorio.";
    else if ([...name].length > L.nameMaxChars) e.displayName = `Máximo ${L.nameMaxChars} caracteres.`;
    const age = parseDecimal(f.age);
    if (!Number.isInteger(age) || !checkRange(age, L.ageMin, L.ageMax))
      e.age = `La edad debe estar entre ${L.ageMin} y ${L.ageMax} años.`;
    if (!checkRange(parseDecimal(f.heightCm), L.heightCmMin, L.heightCmMax))
      e.heightCm = `La altura debe estar entre ${L.heightCmMin} y ${L.heightCmMax} cm.`;
    if (!checkRange(parseDecimal(f.weightKg), L.weightKgMin, L.weightKgMax))
      e.weightKg = `El peso debe estar entre ${L.weightKgMin} y ${L.weightKgMax} kg.`;
    if (f.waistCm.trim() && !checkRange(parseDecimal(f.waistCm), L.waistCmMin, L.waistCmMax))
      e.waistCm = `La cintura debe estar entre ${L.waistCmMin} y ${L.waistCmMax} cm.`;
    if (!f.experience) e.experience = "Elige tu experiencia.";
  }
  if (step === "equipment" && f.equipment.length === 0) {
    e.equipment = "Marca al menos una opción (puede ser «Sin material»).";
  }
  if (step === "goals") {
    if (f.goals.length === 0) e.goals = "Elige al menos un objetivo.";
    else if (!f.primaryGoal || !f.goals.includes(f.primaryGoal))
      e.primaryGoal = "Marca cuál de tus objetivos es el principal.";
  }
  if (step === "availability") {
    if (f.days.length === 0) e.days = "Elige al menos un día disponible.";
    const pref = parseDecimal(f.preferredMin);
    const max = parseDecimal(f.maxMin);
    const range = `entre ${L.sessionMinMin} minutos y ${L.sessionMinMax / 60} horas`;
    if (!Number.isInteger(pref) || !checkRange(pref, L.sessionMinMin, L.sessionMinMax))
      e.preferredMin = `La duración preferida debe estar ${range}.`;
    if (!Number.isInteger(max) || !checkRange(max, L.sessionMinMin, L.sessionMinMax))
      e.maxMin = `La duración máxima debe estar ${range}.`;
    if (!e.preferredMin && !e.maxMin && pref > max) e.preferredMin = "La duración preferida no puede superar la máxima.";
  }
  return e;
}

export function validateAll(f: ProfileForm): { step: StepId; errors: FieldErrors } | null {
  for (const s of STEPS) {
    const errors = validateStep(s.id, f);
    if (Object.keys(errors).length > 0) return { step: s.id, errors };
  }
  return null;
}

/** Converts a valid form to the IPC payload in SI units. Call `validateAll` first. */
export function toInput(f: ProfileForm): UserProfileInput {
  const waist = f.waistCm.trim();
  return {
    display_name: f.displayName.trim(),
    age_years: parseDecimal(f.age),
    sex: f.sex === "" ? null : f.sex,
    height_m: round(parseDecimal(f.heightCm) / 100, 4),
    body_mass_kg: round(parseDecimal(f.weightKg), 2),
    waist_circumference_m: waist ? round(parseDecimal(waist) / 100, 4) : null,
    training_experience: f.experience as TrainingExperience,
    equipment: [...f.equipment],
    goals: [...f.goals],
    primary_goal: f.primaryGoal as GoalId,
    available_days: [...f.days],
    preferred_session_duration_s: parseDecimal(f.preferredMin) * 60,
    max_session_duration_s: parseDecimal(f.maxMin) * 60,
  };
}

/** Maps a Rust field name (snake_case, SI) to the form field and its step. */
export const RUST_FIELD_TO_FORM: Record<string, { field: keyof ProfileForm; step: StepId }> = {
  display_name: { field: "displayName", step: "profile" },
  age_years: { field: "age", step: "profile" },
  height_m: { field: "heightCm", step: "profile" },
  body_mass_kg: { field: "weightKg", step: "profile" },
  waist_circumference_m: { field: "waistCm", step: "profile" },
  equipment: { field: "equipment", step: "equipment" },
  goals: { field: "goals", step: "goals" },
  primary_goal: { field: "primaryGoal", step: "goals" },
  available_days: { field: "days", step: "availability" },
  preferred_session_duration_s: { field: "preferredMin", step: "availability" },
  max_session_duration_s: { field: "maxMin", step: "availability" },
};

export function toggle<T>(list: readonly T[], item: T): T[] {
  return list.includes(item) ? list.filter((x) => x !== item) : [...list, item];
}

/** Toggling goals keeps the primary goal consistent: removing it clears it. */
export function toggleGoal(f: ProfileForm, goal: GoalId): ProfileForm {
  const goals = toggle(f.goals, goal);
  let primaryGoal = f.primaryGoal;
  if (!goals.includes(goal) && primaryGoal === goal) primaryGoal = "";
  // The first goal chosen becomes primary by default; it can be changed.
  if (goals.includes(goal) && goals.length === 1 && primaryGoal === "") primaryGoal = goal;
  return { ...f, goals, primaryGoal };
}
