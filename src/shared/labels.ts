// Spanish UI labels for the closed vocabularies. Ids come from Rust (ts-rs bindings).
import type { EquipmentId } from "../ipc/bindings/EquipmentId";
import type { GoalId } from "../ipc/bindings/GoalId";
import type { Sex } from "../ipc/bindings/Sex";
import type { TrainingExperience } from "../ipc/bindings/TrainingExperience";
import type { Weekday } from "../ipc/bindings/Weekday";

export const SEX_LABELS: Record<Sex, string> = { female: "Mujer", male: "Hombre" };

export const EXPERIENCE_OPTIONS: { id: TrainingExperience; label: string; hint: string }[] = [
  { id: "none", label: "Sin experiencia", hint: "Nunca he entrenado de forma regular" },
  { id: "beginner", label: "Principiante", hint: "Orientativo: menos de 6 meses" },
  { id: "intermediate", label: "Intermedio", hint: "Orientativo: de 6 meses a 3 años" },
  { id: "advanced", label: "Avanzado", hint: "Orientativo: más de 3 años" },
];

export const EQUIPMENT_OPTIONS: { id: EquipmentId; label: string }[] = [
  { id: "full-gym", label: "Gimnasio completo" },
  { id: "dumbbell", label: "Mancuernas" },
  { id: "barbell", label: "Barras y discos" },
  { id: "machine", label: "Máquinas" },
  { id: "cable", label: "Poleas" },
  { id: "kettlebell", label: "Kettlebells" },
  { id: "band", label: "Bandas elásticas" },
  { id: "pull-up-bar", label: "Barra de dominadas" },
  { id: "dip-bars", label: "Paralelas" },
  { id: "medicine-ball", label: "Balón medicinal" },
  { id: "plyo-box", label: "Cajón de pliometría" },
  { id: "bodyweight", label: "Sin material" },
];

export const GOAL_OPTIONS: { id: GoalId; label: string }[] = [
  { id: "health-longevity", label: "Salud y longevidad" },
  { id: "strength", label: "Fuerza" },
  { id: "hypertrophy", label: "Hipertrofia" },
  { id: "power", label: "Potencia" },
  { id: "speed", label: "Velocidad" },
  { id: "cardiorespiratory-endurance", label: "VO2max y resistencia cardiovascular" },
  { id: "agility", label: "Agilidad" },
  { id: "mobility", label: "Movilidad" },
  { id: "calisthenics", label: "Calistenia" },
  { id: "body-control", label: "Control corporal" },
];

export const WEEKDAY_OPTIONS: { id: Weekday; short: string; label: string }[] = [
  { id: "monday", short: "L", label: "Lunes" },
  { id: "tuesday", short: "M", label: "Martes" },
  { id: "wednesday", short: "X", label: "Miércoles" },
  { id: "thursday", short: "J", label: "Jueves" },
  { id: "friday", short: "V", label: "Viernes" },
  { id: "saturday", short: "S", label: "Sábado" },
  { id: "sunday", short: "D", label: "Domingo" },
];

/** Stored routine names stay as they are ("Workout A"); on screen they read "Sesión A". */
export function sessionName(title: string): string {
  return title.replace(/^Workout (?=\S)/, "Sesión ");
}

/** Session name inside a sentence: "la sesión A" or «Pierna pesada». */
export function sessionInText(title: string): string {
  const name = sessionName(title);
  return name.startsWith("Sesión ") ? `la s${name.slice(1)}` : `«${name}»`;
}
