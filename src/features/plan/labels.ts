// Spanish labels for plan and calendar vocabularies. Ids come from Rust (ts-rs).
import type { EntryKind } from "../../ipc/bindings/EntryKind";
import type { EntryStatus } from "../../ipc/bindings/EntryStatus";
import type { GoalId } from "../../ipc/bindings/GoalId";
import type { Inclusion } from "../../ipc/bindings/Inclusion";
import type { SlotId } from "../../ipc/bindings/SlotId";

export const SLOT_LABELS: Record<SlotId, string> = {
  "horizontal-push": "Empuje horizontal",
  "vertical-pull": "Tracción vertical",
  "knee-dominant": "Dominante de rodilla",
  "knee-flexion": "Flexión de rodilla",
  calf: "Pantorrilla",
  accessory: "Accesorio opcional",
  "hip-extension": "Extensión de cadera",
  "upper-push": "Empuje horizontal o vertical",
  "horizontal-pull": "Tracción horizontal",
  "knee-extension": "Extensión de rodilla",
  "shoulders-arms": "Hombros o brazos",
  core: "Core o estabilidad",
};

export const ENTRY_KIND_LABELS: Record<EntryKind, string> = {
  strength: "Fuerza",
  sport: "Deporte",
  cardio: "Cardio (opcional)",
  mobility: "Movilidad",
  test: "Test",
  rest: "Día libre",
};

export const ENTRY_KIND_ICONS: Record<EntryKind, string> = {
  strength: "🏋",
  sport: "🎾",
  cardio: "🚴",
  mobility: "🧘",
  test: "📋",
  rest: "☾",
};

export const STATUS_LABELS: Record<EntryStatus, string> = { pending: "Pendiente", completed: "Completada", skipped: "Omitida" };

export const INCLUSION_LABELS: Record<Inclusion, string> = {
  direct: "Con series directas",
  "indirect-only": "Solo indirectas",
  "not-included": "No incluidos",
};

export const GROUP_LABELS: Record<string, string> = {
  chest: "Pecho",
  shoulders: "Hombros",
  back: "Espalda",
  arms: "Brazos",
  forearms: "Antebrazos",
  core: "Core",
  "lower-back": "Zona lumbar",
  glutes: "Glúteos",
  adductors: "Aductores",
  quads: "Cuádriceps",
  hamstrings: "Isquiotibiales",
  calves: "Pantorrillas",
  shins: "Tibiales",
};

export const GOAL_LABELS: Partial<Record<GoalId, string>> = {
  strength: "fuerza",
  hypertrophy: "hipertrofia",
  power: "potencia",
  "health-longevity": "salud",
};

export const FULL_BODY_NOTE =
  "La ACSM 2026 recomienda entrenar fuerza al menos 2 veces por semana, trabajando todos los grandes grupos musculares. No exige que cada sesión sea de cuerpo completo: esa es una elección de tu plan.";

export const WEIGHTED_NOTE =
  "Estimación ponderada: directas + factor × indirectas. Es una convención de la app, no una equivalencia fisiológica.";
