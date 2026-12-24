// Texts of the recommendations screen. Every rule, threshold and confidence level is
// computed in Rust; these only put the codes and data into Spanish. No diagnosis, no
// causes inferred from correlations, and every mention of pain refers to a health
// professional (the text test in RecommendationsScreen.test.tsx walks all of them).
import type { ActionCode } from "../../ipc/bindings/ActionCode";
import type { ConfidenceLevel } from "../../ipc/bindings/ConfidenceLevel";
import type { ConfidenceReason } from "../../ipc/bindings/ConfidenceReason";
import type { CoverageStatus } from "../../ipc/bindings/CoverageStatus";
import type { Decision } from "../../ipc/bindings/Decision";
import type { Destination } from "../../ipc/bindings/Destination";
import type { DiffTrend } from "../../ipc/bindings/DiffTrend";
import type { DismissReason } from "../../ipc/bindings/DismissReason";
import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { MarkKind } from "../../ipc/bindings/MarkKind";
import type { ParamOrigin } from "../../ipc/bindings/ParamOrigin";
import type { ParamUnit } from "../../ipc/bindings/ParamUnit";
import type { RuleId } from "../../ipc/bindings/RuleId";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { formatLoad, formatNumber } from "../../shared/units";
import { SIDE_LABELS } from "../assessment/labels";
import { fmt } from "../dashboard/labels";

export const RULE_ORDER: RuleId[] = [
  "exercise-stagnation",
  "volume-deficit",
  "recovery-decline",
  "side-difference",
  "goal-stalled",
  "power-decline",
];

export const RULE_LABELS: Record<RuleId, string> = {
  "exercise-stagnation": "Estancamiento de un ejercicio",
  "volume-deficit": "Volumen por debajo de lo configurado",
  "recovery-decline": "Deterioro repetido en tus métricas",
  "side-difference": "Diferencia entre lados",
  "goal-stalled": "Objetivo sin progreso",
  "power-decline": "Caída repetida de potencia o velocidad",
};

/** What each rule checks, in one sentence (Reglas tab and coverage). */
export const RULE_HINTS: Record<RuleId, string> = {
  "exercise-stagnation": "Un ejercicio sin mejora de su mejor marca durante varias semanas con sesiones suficientes.",
  "volume-deficit": "Series directas semanales de un grupo por debajo de tu objetivo o, sin objetivo, de lo planificado.",
  "recovery-decline": "Varias métricas que empeoran en cambios seguidos, más allá del error de medición cuando se conoce.",
  "side-difference": "Diferencia entre el lado derecho y el izquierdo de un test por encima del umbral.",
  "goal-stalled": "Un objetivo abierto sin etapa, hito ni mejora durante varias semanas.",
  "power-decline": "Saltos, lanzamientos, sprint o agilidad que empeoran en medidas seguidas.",
};

export const COVERAGE_LABELS: Record<CoverageStatus, string> = {
  triggered: "con consejos",
  "nothing-detected": "evaluada, nada detectado",
  "missing-data": "faltan datos para evaluarla",
};

export const CONFIDENCE_LABELS: Record<ConfidenceLevel, string> = {
  low: "Confianza baja",
  moderate: "Confianza moderada",
  high: "Confianza alta",
};

export const REASON_LABELS: Record<ConfidenceReason, string> = {
  "few-data": "datos justos para la regla",
  "estimated-values": "valores estimados",
  "no-reliability": "sin dato de fiabilidad verificado",
  "conditions-differ": "condiciones distintas entre medidas",
  "missing-rir": "más de la mitad de las series sin RIR",
  "planned-reference": "referencia tomada del plan (sin objetivo propio)",
  "within-error": "dentro del error de medición",
};

export const ORIGIN_LABELS: Record<ParamOrigin, string> = {
  product: "criterio de producto, sin fuente",
  "skill-heuristic": "heurística de práctica habitual, sin estudio que fije el número",
  user: "valor que has elegido",
};

export const CONFIDENCE_NOTE =
  "La confianza depende de cuántos datos hay y de su calidad (criterio de producto, sin fuente). No es una probabilidad.";

export const NOT_DIAGNOSIS = "No es un diagnóstico médico.";
export const NOTHING_CHANGED = "No se ha cambiado nada de tu plan.";
export const EMPTY_TEXT = "Sin consejos con tus datos actuales";
export const POWER_WARNING =
  "Puede deberse a fatiga o a cambios en las condiciones del test. No indica por sí solo falta de fuerza.";
export const SIDES_WARNING =
  "No es un diagnóstico. Una diferencia entre lados no indica por sí sola un problema; si hay dolor o molestias, consulta a un profesional sanitario.";
export const RECOVERY_NOTE =
  "Una tendencia no explica por sí sola la causa. Si hay dolor, mareo u otros síntomas, consulta a un profesional sanitario.";
/** What the finding does not mean, always in plain sight on its card. */
export const WARNINGS: Partial<Record<RuleId, string>> = {
  "recovery-decline": RECOVERY_NOTE,
  "side-difference": SIDES_WARNING,
  "power-decline": POWER_WARNING,
};
export const FATIGUE_QUESTION = "¿Cómo de cansado te notas estos días? (opcional)";
export const FATIGUE_LEVELS: Record<number, string> = { 1: "Muy poco", 2: "Poco", 3: "Normal", 4: "Bastante", 5: "Mucho" };

export const ACTION_LABELS: Record<ActionCode, string> = {
  "review-load": "Revisar la carga: repetir la misma buscando más repeticiones o ajustar el incremento.",
  "review-reps": "Revisar el rango de repeticiones o el RIR objetivo del ejercicio.",
  "review-technique": "Revisar la técnica en la ficha del ejercicio.",
  "review-recovery": "Revisar la recuperación: días entre sesiones, sueño y estrés.",
  "review-volume": "Revisar las series del ejercicio y de su grupo en el plan.",
  "add-sets-to-existing": "Sumar 1–2 series (criterio de producto) a un ejercicio que ya haces del grupo; lo decides tú en el plan.",
  "add-exercise": "Añadir uno de los ejercicios alternativos (lo decides tú).",
  "keep-volume": "Mantener el volumen actual si encaja con tu momento.",
  "review-sleep-and-stress": "Revisar sueño, estrés y descanso entre sesiones.",
  "review-recent-sessions": "Revisar tus sesiones recientes en el historial.",
  "consider-lighter-week": "Valorar una semana más ligera (descarga opcional; heurística, no requisito).",
  "see-professional-if-symptoms": "Si hay dolor, mareo u otros síntomas, consulta a un profesional sanitario.",
  "retest-standardized": "Repetir el test con las mismas condiciones: hora, calentamiento, superficie y método.",
  "compare-side-trends": "Seguir la evolución de cada lado en los próximos resultados.",
  "try-next-step": "Trabajar el siguiente paso propuesto.",
  "add-intermediate-stage": "Añadir el escalón intermedio como etapa propia (lo decides tú).",
  "log-attempts": "Registrar intentos para poder ver si hay progreso.",
  "review-progression": "Revisar la progresión del objetivo.",
  "review-rest-before-test": "Hacer el próximo test en las mismas condiciones que los anteriores (por ejemplo, sin entrenamiento intenso el día previo).",
  "compare-with-strength": "Comparar con la evolución de tu fuerza en entrenamiento.",
};

export const DESTINATION_LABELS: Record<Destination, string> = {
  plan: "Abrir plan",
  library: "Abrir ejercicios",
  goal: "Abrir objetivo",
  assessment: "Abrir medidas",
  history: "Abrir historial",
};

export const DECISION_LABELS: Record<Decision, string> = {
  accepted: "Lo tendré en cuenta",
  ignored: "Ahora no",
  dismissed: "No me sirve",
  restored: "Recuperado",
};

export const DISMISS_LABELS: Record<DismissReason, string> = {
  "not-applicable": "no aplica",
  incorrect: "incorrecta",
  "already-known": "ya lo sabía",
  other: "otro",
};

export const DIFF_TREND_LABELS: Record<DiffTrend, string> = {
  narrowing: "la diferencia se reduce",
  widening: "la diferencia aumenta",
  stable: "la diferencia se mantiene",
};

export const MARK_LABELS: Record<MarkKind, string> = {
  e1rm: "1RM estimado",
  load: "carga máxima",
  reps: "repeticiones",
  duration: "duración",
};

export const PARAM_LABELS: Record<string, string> = {
  stagnation_weeks: "Semanas sin mejora",
  stagnation_min_sessions: "Sesiones mínimas en esas semanas",
  volume_weeks: "Semanas seguidas con déficit",
  recovery_declines: "Cambios seguidos que empeoran",
  recovery_min_series: "Métricas que empeoran a la vez",
  recovery_window_days: "Días en que debe estar el último dato",
  asymmetry_pct: "Diferencia mínima entre lados",
  goal_stall_weeks: "Semanas sin progreso del objetivo",
  power_declines: "Medidas seguidas que empeoran",
  power_window_days: "Días en que debe estar la última medida",
  ignore_days: "Días que se oculta un consejo al decir «Ahora no»",
};

const PARAM_UNITS: Record<ParamUnit, [string, string]> = {
  weeks: ["semana", "semanas"],
  sessions: ["sesión", "sesiones"],
  days: ["día", "días"],
  percent: ["%", "%"],
  count: ["", ""],
};

export function paramValue(value: number, unit: ParamUnit): string {
  if (unit === "percent") return `${value} %`;
  const [one, many] = PARAM_UNITS[unit];
  return many ? `${value} ${value === 1 ? one : many}` : String(value);
}

/** "4 y 3", "4, 3 y 2". */
export function listText(items: string[]): string {
  if (items.length <= 1) return items.join("");
  return `${items.slice(0, -1).join(", ")} y ${items[items.length - 1]}`;
}

/** Value with unit; loads follow the training weight unit. */
export function valueText(si: number | null | undefined, unit: DisplayUnit, step: number | undefined, wu: WeightUnit): string {
  if (si === null || si === undefined) return "—";
  if (unit === "kg" && wu === "lb") return formatLoad(si, "lb");
  return fmt(si, unit, step);
}

export function markText(v: number, kind: MarkKind, step: number, wu: WeightUnit): string {
  if (kind === "reps") return `${formatNumber(v)} rep.`;
  if (kind === "duration") return `${formatNumber(v)} s`;
  return valueText(v, "kg", step, wu);
}

/** Subject name; the global recovery recommendation has none. */
export const subjectName = (r: RuleRecommendation) => r.subject.name || "Varias métricas";

export const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

function sideName(name: string, side: RuleRecommendation["subject"]["side"]): string {
  const s = SIDE_LABELS[side];
  return s ? `${name} · ${s.toLowerCase()}` : name;
}

/** The same finding as a short title, without figures. */
export function adviceTitle(r: RuleRecommendation): string {
  const name = sideName(r.subject.name, r.subject.side);
  const weeks = (id: string) => plural(r.rule.params.find((p) => p.id === id)?.value ?? 0, "semana", "semanas");
  switch (r.evidence.rule) {
    case "exercise-stagnation":
      return `${name}: ${weeks("stagnation_weeks")} sin mejorar tu marca`;
    case "volume-deficit":
      return `${name}: menos series de las ${r.evidence.reference === "target" ? "que te propusiste" : "planificadas"}`;
    case "recovery-decline":
      return "Varias medidas han empeorado en sus últimos registros";
    case "side-difference":
      return `${name}: diferencia entre lados`;
    case "goal-stalled":
      return `${name}: ${weeks("goal_stall_weeks")} sin avances`;
    case "power-decline":
      return `${name}: medidas que empeoran`;
  }
}

/** "Qué se ha detectado", one sentence per recommendation. */
export function detectedText(r: RuleRecommendation, wu: WeightUnit): string {
  const e = r.evidence;
  const name = sideName(r.subject.name, r.subject.side);
  const weeks = (id: string) => r.rule.params.find((p) => p.id === id)?.value ?? 0;
  switch (e.rule) {
    case "exercise-stagnation":
      return `${name}: tu mejor ${MARK_LABELS[e.mark_kind]} de las últimas ${weeks("stagnation_weeks")} semanas (${markText(e.best_in_window, e.mark_kind, e.increment_kg, wu)}, ${plural(e.sessions_in_window, "sesión", "sesiones")}) no supera la anterior (${markText(e.best_before, e.mark_kind, e.increment_kg, wu)}).`;
    case "volume-deficit": {
      const ref = e.reference === "target" ? "tu objetivo semanal" : "lo planificado";
      return `${name}: series directas por debajo de ${ref} ${plural(e.weeks.length, "semana", "semanas")} seguidas, déficit de ${listText(e.weeks.map((w) => formatNumber(w.deficit)))} series.`;
    }
    case "recovery-decline":
      return `${plural(e.series.length, "métrica empeora", "métricas empeoran")} en cambios seguidos en los últimos ${e.window_days} días: ${listText(e.series.map((s) => sideName(s.name, s.side)))}.`;
    case "side-difference": {
      const last = e.pairs[e.pairs.length - 1];
      return last
        ? `${name}: diferencia ${valueText(last.diff_abs, e.unit, e.step_si, wu)} (${last.diff_pct} %) entre el lado derecho y el izquierdo.`
        : name;
    }
    case "goal-stalled":
      return e.entries_in_window === 0
        ? `${name}: sin intentos registrados en las últimas ${weeks("goal_stall_weeks")} semanas.`
        : `${name}: sin etapa, hito ni mejora en las últimas ${weeks("goal_stall_weeks")} semanas.`;
    case "power-decline":
      return `${sideName(e.series.name, e.series.side)}: ${plural(e.series.declines, "medida empeora", "medidas seguidas empeoran")} respecto a la anterior.`;
  }
}

/** Every fixed text of the screen, for the wording test. */
export const ALL_FIXED_TEXTS: string[] = [
  ...Object.values(RULE_LABELS),
  ...Object.values(RULE_HINTS),
  ...Object.values(ACTION_LABELS),
  ...Object.values(REASON_LABELS),
  ...Object.values(COVERAGE_LABELS),
  NOT_DIAGNOSIS,
  NOTHING_CHANGED,
  EMPTY_TEXT,
  POWER_WARNING,
  SIDES_WARNING,
  RECOVERY_NOTE,
  FATIGUE_QUESTION,
  CONFIDENCE_NOTE,
];
