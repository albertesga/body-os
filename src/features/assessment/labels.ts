// Texts and display helpers of the Monthly Assessment module. Values are stored in SI;
// the display unit of each metric only changes how they are shown and typed.
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { ErrorVerdict } from "../../ipc/bindings/ErrorVerdict";
import type { EvidenceClass } from "../../ipc/bindings/EvidenceClass";
import type { ExtraField } from "../../ipc/bindings/ExtraField";
import type { GripType } from "../../ipc/bindings/GripType";
import type { Intensity } from "../../ipc/bindings/Intensity";
import type { MeasurementSource } from "../../ipc/bindings/MeasurementSource";
import type { MetricCategory } from "../../ipc/bindings/MetricCategory";
import type { ReadinessItem } from "../../ipc/bindings/ReadinessItem";
import type { ReadinessOutcome } from "../../ipc/bindings/ReadinessOutcome";
import type { ReferenceKind } from "../../ipc/bindings/ReferenceKind";
import type { ReliabilityStatistic } from "../../ipc/bindings/ReliabilityStatistic";
import type { Side } from "../../ipc/bindings/Side";
import type { StopReason } from "../../ipc/bindings/StopReason";
import type { TimingMethod } from "../../ipc/bindings/TimingMethod";
import type { ValueKind } from "../../ipc/bindings/ValueKind";
import { formatNumber } from "../../shared/units";

export const CATEGORIES: { id: MetricCategory; letter: string; label: string }[] = [
  { id: "strength-endurance", letter: "A", label: "Fuerza y resistencia muscular" },
  { id: "power-jumps", letter: "B", label: "Potencia y saltos" },
  { id: "speed-agility", letter: "C", label: "Velocidad y agilidad" },
  { id: "cardio", letter: "D", label: "Capacidad cardiovascular" },
  { id: "mobility", letter: "E", label: "Movilidad" },
  { id: "balance-coordination", letter: "F", label: "Equilibrio y coordinación" },
  { id: "body-composition", letter: "G", label: "Composición corporal" },
  { id: "skills-calisthenics", letter: "H", label: "Habilidades y calistenia" },
];

export const categoryLabel = (c: MetricCategory) => {
  const x = CATEGORIES.find((k) => k.id === c);
  return x ? `${x.letter}. ${x.label}` : c;
};

export const EVIDENCE_LABELS: Record<EvidenceClass, string> = {
  validated: "Validada",
  estimate: "Estimación",
  personal: "Personal",
};

export const EVIDENCE_HINTS: Record<EvidenceClass, string> = {
  validated: "Protocolo con datos de fiabilidad o validez publicados y leídos en la fuente, o medición de referencia.",
  estimate: "Valor derivado de un modelo, no medido directamente.",
  personal: "Sin validación verificada: compárala solo contigo con el mismo protocolo.",
};

export const INTENSITY_LABELS: Record<Intensity, string> = {
  max: "Máxima",
  submax: "Submáxima",
  "non-fatiguing": "No fatigante",
};

export const UNIT_LABELS: Record<DisplayUnit, string> = {
  kg: "kg",
  cm: "cm",
  m: "m",
  s: "s",
  reps: "reps",
  bpm: "lpm",
  "ml-kg-min": "ml/kg/min",
  deg: "°",
  level: "nivel",
};

export const SOURCE_LABELS: Record<MeasurementSource, string> = {
  lab: "Laboratorio",
  field: "Prueba de campo",
  manual: "Medición manual",
  wearable: "Wearable (estimación)",
  formula: "Fórmula (estimación)",
  "bia-scale": "Báscula de bioimpedancia (estimación)",
};

export const VALUE_KIND_LABELS: Record<ValueKind, string> = { measured: "Medido", estimated: "Estimación" };

export const SIDE_LABELS: Record<Side, string> = { none: "", left: "Izquierdo", right: "Derecho" };

export const GRIP_LABELS: Record<GripType, string> = {
  pronated: "Prono",
  supinated: "Supino",
  mixed: "Mixto",
  straps: "Con straps",
};

export const TIMING_LABELS: Record<TimingMethod, string> = {
  photocells: "Fotocélulas",
  "contact-mat": "Alfombra o plataforma de contacto",
  "video-app": "App de vídeo",
  stopwatch: "Cronómetro manual",
  other: "Otro",
};

export const STOP_LABELS: Record<StopReason, string> = {
  symptoms: "Detenido por síntomas",
  pain: "Detenido por dolor",
  technique: "Técnica no válida",
};

export const EXTRA_LABELS: Record<ExtraField, string> = {
  "body-mass": "Masa corporal (kg)",
  "external-load": "Lastre (kg)",
  "grip-type": "Tipo de agarre",
  "timing-method": "Método de medida",
};

export const REFERENCE_LABELS: Record<ReferenceKind, string> = {
  last: "Último resultado",
  best: "Mejor histórico",
  "three-months": "Hace 3 meses",
  "six-months": "Hace 6 meses",
  "twelve-months": "Hace 1 año",
};

export const STAT_LABELS: Record<ReliabilityStatistic, string> = {
  icc: "ICC",
  "cv-percent": "CV",
  "typical-error": "Error típico",
  sem: "SEM",
  mdc95: "MDC95",
  mdc90: "MDC90",
};

export const READINESS_ITEMS: { id: ReadinessItem; label: string }[] = [
  { id: "chest-pain", label: "Dolor u opresión en el pecho, en reposo o al hacer esfuerzo" },
  { id: "dizziness", label: "Mareo o desmayo" },
  { id: "unusual-breathlessness", label: "Falta de aire inusual para el esfuerzo" },
  { id: "palpitations", label: "Palpitaciones o latidos irregulares" },
  { id: "other-symptoms", label: "Otros síntomas que te preocupen" },
  { id: "known-disease", label: "Enfermedad cardiovascular, metabólica o renal diagnosticada" },
  { id: "pain-in-area", label: "Dolor o lesión en la zona que trabaja la prueba" },
  { id: "no-experience", label: "No tengo experiencia con este tipo de prueba o ejercicio" },
];

/** Signs or symptoms: they stop maximal and submaximal tests that day (Rust repeats the rule). */
export const SYMPTOM_ITEMS: ReadinessItem[] = ["chest-pain", "dizziness", "unusual-breathlessness", "palpitations", "other-symptoms"];

export const READINESS_OUTCOME_LABELS: Record<ReadinessOutcome, string> = {
  clear: "No has marcado avisos. Detén la prueba ante cualquier síntoma; esto no sustituye una valoración profesional.",
  caution: "Precaución: empieza por las versiones submáximas y no hagas 1RM directo.",
  "not-cleared": "Hoy no se ofrecen pruebas máximas. Siguen disponibles las pruebas no fatigantes, como movilidad o composición corporal.",
};

export const SYMPTOM_BLOCK_TEXT =
  "Has marcado síntomas hoy: tampoco se ofrecen pruebas submáximas. Siguen disponibles las no fatigantes, como movilidad o composición corporal.";

export const TIMING_DIFFERS_TEXT = "método de cronometraje distinto: no comparable directamente";
export const BOTH_ESTIMATES_TEXT = "ambos valores son estimaciones";

export const VERDICT_TEXT: Record<ErrorVerdict, string> = {
  within: "dentro del error de medición",
  beyond: "mayor que el error de medición",
  unknown: "sin dato de fiabilidad verificado; no se puede saber si el cambio supera el error",
};

export const POPULATION_NOTE = "Valor de la población del estudio: tu error puede ser distinto.";

/** Short readable citation, e.g. "Chisholm et al. 2012". */
export function shortCitation(sources: { id: string; authors: string; year: number }[], id: string): string {
  const s = sources.find((x) => x.id === id);
  if (!s) return id;
  const first = s.authors.split(",")[0]!.trim().split(" ")[0]!;
  const many = s.authors.includes(",") || s.authors.includes("et al");
  return `${first}${many ? " et al." : ""} ${s.year}`;
}

/** Test conditions in one line; "sin condiciones anotadas" when nothing was noted. */
export function conditionsText(m: {
  timing_method: TimingMethod | null;
  conditions: {
    local_time: string | null; warmup_done: boolean | null; surface_or_equipment: string | null; sleep_quality: number | null;
    hard_training_24h: boolean | null; discomfort: number | null; notes: string | null;
  };
}): string {
  const c = m.conditions;
  const parts = [
    m.timing_method && TIMING_LABELS[m.timing_method],
    c.local_time && `a las ${c.local_time}`,
    c.warmup_done !== null && (c.warmup_done ? "con calentamiento" : "sin calentamiento"),
    c.surface_or_equipment,
    c.sleep_quality !== null && `sueño ${c.sleep_quality}/5`,
    c.hard_training_24h !== null && (c.hard_training_24h ? "entrenamiento intenso en 24 h" : "sin entrenamiento intenso en 24 h"),
    c.discomfort !== null && `molestias ${c.discomfort}/10`,
  ].filter((x): x is string => typeof x === "string" && x.length > 0);
  return parts.length ? parts.join(" · ") : "sin condiciones anotadas";
}

/** SI → display value. */
export function toUnit(si: number, unit: DisplayUnit): number {
  return unit === "cm" ? si * 100 : si;
}

/** Display value → SI is done in Rust; this only formats. */
export function formatValue(si: number | null | undefined, unit: DisplayUnit): string {
  if (si === null || si === undefined) return "—";
  const v = toUnit(si, unit);
  const rounded = unit === "s" ? Math.round(v * 100) / 100 : Math.round(v * 10) / 10;
  return `${formatNumber(rounded)} ${UNIT_LABELS[unit]}`;
}

export function formatDiff(si: number, unit: DisplayUnit): string {
  const v = toUnit(si, unit);
  const rounded = unit === "s" ? Math.round(v * 100) / 100 : Math.round(v * 10) / 10;
  const sign = rounded > 0 ? "+" : rounded < 0 ? "−" : "±";
  return `${sign}${formatNumber(Math.abs(rounded))} ${UNIT_LABELS[unit]}`;
}

export function formatDay(iso: string): string {
  const [y, m, d] = iso.slice(0, 10).split("-").map(Number);
  return new Date(y ?? 2000, (m ?? 1) - 1, d ?? 1).toLocaleDateString("es-ES", { day: "numeric", month: "short", year: "numeric" });
}

/** Local date and time → UTC instant `YYYY-MM-DDTHH:MM:SSZ`. */
export function toUtcInstant(day: string, time: string): string {
  return new Date(`${day}T${time}:00`).toISOString().replace(/\.\d{3}Z$/, "Z");
}

export function nowTime(d: Date = new Date()): string {
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}
