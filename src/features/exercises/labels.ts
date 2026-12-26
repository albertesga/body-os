// Spanish labels for the exercise vocabularies. Ids come from Rust (ts-rs bindings).
import type { Coverage } from "../../ipc/bindings/Coverage";
import type { EquipmentKind } from "../../ipc/bindings/EquipmentKind";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseLevel } from "../../ipc/bindings/ExerciseLevel";
import type { FlexibilityRole } from "../../ipc/bindings/FlexibilityRole";
import type { FlexibilityZone } from "../../ipc/bindings/FlexibilityZone";
import type { MovementPattern } from "../../ipc/bindings/MovementPattern";
import type { Participation } from "../../ipc/bindings/Participation";
import type { PrescriptionKind } from "../../ipc/bindings/PrescriptionKind";
import type { SelectionRole } from "../../ipc/bindings/SelectionRole";

export const PATTERN_LABELS: Record<MovementPattern, string> = {
  squat: "Sentadilla",
  hinge: "Bisagra de cadera",
  lunge: "Zancada",
  "horizontal-push": "Empuje horizontal",
  "vertical-push": "Empuje vertical",
  "horizontal-pull": "Tracción horizontal",
  "vertical-pull": "Tracción vertical",
  "trunk-flexion": "Flexión de tronco",
  "anti-lateral-flexion": "Anti-inclinación lateral",
  carry: "Transporte",
  rotation: "Rotación",
  "anti-rotation": "Anti-rotación",
  "anti-extension": "Anti-extensión",
  "isolation-upper": "Aislamiento tren superior",
  "isolation-lower": "Aislamiento tren inferior",
  locomotion: "Locomoción",
  "cardio-machine": "Cardio en máquina",
  mobility: "Movilidad",
  jump: "Salto",
};

export const EQUIPMENT_KIND_LABELS: Record<EquipmentKind, string> = {
  bodyweight: "Peso corporal",
  barbell: "Barra",
  dumbbell: "Mancuernas",
  kettlebell: "Kettlebell",
  cable: "Polea",
  machine: "Máquina",
  band: "Banda elástica",
  smith: "Multipower",
  rack: "Rack",
  bench: "Banco",
  "pull-up-bar": "Barra de dominadas",
  "dip-bars": "Paralelas",
  "medicine-ball": "Balón medicinal",
  "plyo-box": "Cajón",
  trx: "Suspensión (TRX)",
  sled: "Trineo",
  bike: "Bicicleta",
  rower: "Remo",
  treadmill: "Cinta",
  other: "Otro material",
};

export const LEVEL_LABELS: Record<ExerciseLevel, string> = { beginner: "Principiante", intermediate: "Intermedio", advanced: "Avanzado" };

export const PARTICIPATION_LABELS: Record<Participation, string> = { primary: "Principal", secondary: "Secundario", stabilizer: "Estabilizador" };

export const PARTICIPATION_HINTS: Record<Participation, string> = {
  primary: "Motor principal del movimiento",
  secondary: "Contribuye al movimiento",
  stabilizer: "Sostiene una articulación o el tronco",
};

/** In mobility, participation says what is stretched or moved. */
export const MOBILITY_HINTS: Record<Participation, string> = {
  primary: "Lo que más se estira o se mueve",
  secondary: "También se estira o se mueve",
  stabilizer: "Sostiene la postura",
};

export const ROLE_LABELS: Record<SelectionRole, string> = { reference: "Referencia", secondary: "Secundario", alternative: "Alternativa" };

export const KIND_LABELS: Record<PrescriptionKind, string> = {
  "compound-free": "Multiarticular con peso libre",
  compound: "Multiarticular",
  isolation: "Aislamiento",
  isometric: "Isométrico (por tiempo)",
  mobility: "Movilidad",
  plyometric: "Pliometría",
};

export const FLEXIBILITY_ZONE_LABELS: Record<FlexibilityZone, string> = {
  hamstrings: "Isquios",
  hips: "Caderas",
  "lower-back": "Espalda baja",
  "trunk-rotation": "Rotación de tronco",
};

export const FLEXIBILITY_ROLE_LABELS: Record<FlexibilityRole, string> = { strength: "Fuerza", stretch: "Estiramiento", mobility: "Movilidad" };

/** Recorded by time instead of repetitions (Exercise::is_timed in Rust). */
export const isTimed = (e: Pick<Exercise, "tracking">) => e.tracking.includes("duration_s");

export const COVERAGE_LABELS: Record<Coverage, string> = { covered: "Cubierto", "secondary-only": "Solo secundario", none: "Sin cubrir" };

/** Muscle ids of the anatomy catalog with their Spanish names (exercise-library/muscles.md). */
export const MUSCLE_LABELS: Record<string, string> = {
  "pectoralis-major": "Pectoral mayor",
  "deltoid-anterior": "Deltoides anterior",
  "deltoid-lateral": "Deltoides lateral",
  "deltoid-posterior": "Deltoides posterior",
  "latissimus-dorsi": "Dorsal ancho",
  trapezius: "Trapecio",
  rhomboids: "Romboides",
  "erector-spinae": "Erectores espinales",
  "biceps-brachii": "Bíceps braquial",
  brachialis: "Braquial",
  "triceps-brachii": "Tríceps braquial",
  "forearm-flexors": "Flexores del antebrazo",
  "forearm-extensors": "Extensores del antebrazo",
  "rectus-abdominis": "Recto abdominal",
  obliques: "Oblicuos",
  "transversus-abdominis": "Transverso abdominal",
  quadriceps: "Cuádriceps",
  hamstrings: "Isquiotibiales",
  "gluteus-maximus": "Glúteo mayor",
  "gluteus-medius": "Glúteo medio (abductor)",
  adductors: "Aductores",
  gastrocnemius: "Gastrocnemio",
  soleus: "Sóleo",
  "tibialis-anterior": "Tibial anterior",
};

export const muscleLabel = (id: string) => MUSCLE_LABELS[id] ?? id;

export const PARTICIPATION_DISCLAIMER =
  "La participación es una clasificación funcional según la acción articular y la técnica. No es una medida de activación muscular (EMG) ni indica qué ejercicio es mejor.";

export function formatRange(r: { min: number; max: number }, unit = ""): string {
  return r.min === r.max ? `${r.min}${unit}` : `${r.min}–${r.max}${unit}`;
}

export const HEALTH_NOTICE =
  "Si notas dolor o síntomas, detén el ejercicio y consulta a un profesional sanitario. Plan OS no diagnostica ni sustituye a un profesional.";
