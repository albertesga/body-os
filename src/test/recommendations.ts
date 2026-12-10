// Recommendation fixtures with the exact shapes `get_recommendations` returns (typed by
// the ts-rs bindings). Simulated data.
import type { ParamSpec } from "../ipc/bindings/ParamSpec";
import type { RecommendationSettings } from "../ipc/bindings/RecommendationSettings";
import type { RecommendationsView } from "../ipc/bindings/RecommendationsView";
import type { RuleParam } from "../ipc/bindings/RuleParam";
import type { RuleRecommendation } from "../ipc/bindings/RuleRecommendation";
import type { TrendPoint } from "../ipc/bindings/TrendPoint";

export const SETTINGS: RecommendationSettings = {
  stagnation_weeks: 3,
  stagnation_min_sessions: 3,
  volume_weeks: 2,
  recovery_declines: 2,
  recovery_min_series: 2,
  recovery_window_days: 28,
  asymmetry_pct: 10,
  goal_stall_weeks: 4,
  power_declines: 2,
  power_window_days: 60,
  ignore_days: 14,
};

const SPEC_ROWS: [keyof RecommendationSettings, ParamSpec["rule"], number, number, ParamSpec["unit"]][] = [
  ["stagnation_weeks", "exercise-stagnation", 2, 12, "weeks"],
  ["stagnation_min_sessions", "exercise-stagnation", 2, 10, "sessions"],
  ["volume_weeks", "volume-deficit", 1, 8, "weeks"],
  ["recovery_declines", "recovery-decline", 2, 5, "count"],
  ["recovery_min_series", "recovery-decline", 1, 5, "count"],
  ["recovery_window_days", "recovery-decline", 7, 90, "days"],
  ["asymmetry_pct", "side-difference", 5, 50, "percent"],
  ["goal_stall_weeks", "goal-stalled", 2, 26, "weeks"],
  ["power_declines", "power-decline", 2, 5, "count"],
  ["power_window_days", "power-decline", 14, 180, "days"],
  ["ignore_days", null, 1, 90, "days"],
];

export const SPECS: ParamSpec[] = SPEC_ROWS.map(([id, rule, min, max, unit]) => ({
  id,
  rule,
  default: SETTINGS[id],
  min,
  max,
  unit,
  origin: id === "stagnation_min_sessions" ? "skill-heuristic" : "product",
}));

const params = (rule: ParamSpec["rule"]): RuleParam[] =>
  SPECS.filter((s) => s.rule === rule).map((s) => ({ id: s.id, value: s.default, unit: s.unit, origin: s.origin }));

const pt = (on: string, value: number, in_decline: boolean, extra: Partial<TrendPoint> = {}): TrendPoint => ({
  on,
  value,
  estimated: false,
  in_decline,
  verdict: in_decline ? "unknown" : null,
  conditions: null,
  ...extra,
});

export const STAGNATION: RuleRecommendation = {
  key: "exercise-stagnation:barbell-bench-press",
  rule: { id: "exercise-stagnation", version: 1, params: params("exercise-stagnation") },
  subject: { kind: "exercise", ref_id: "barbell-bench-press", side: "none", name: "Press de banca con barra" },
  evidence: {
    rule: "exercise-stagnation",
    exercise_id: "barbell-bench-press",
    mark_kind: "e1rm",
    window_from: "2026-11-19",
    increment_kg: 2.5,
    sessions_in_window: 3,
    sessions_before: 1,
    best_before: 100,
    best_before_reps: null,
    best_in_window: 97.5,
    best_in_window_reps: null,
    sessions: [
      { session_id: 1, on: "2026-11-12", in_window: false, mark_value: 100, mark_reps: null, without_rir: false, best_load_kg: 80, best_load_reps: 8, avg_rir: 2, working_sets: 4, sets_with_rir: 4 },
      { session_id: 2, on: "2026-11-20", in_window: true, mark_value: 97.5, mark_reps: null, without_rir: false, best_load_kg: 80, best_load_reps: 7, avg_rir: 2, working_sets: 4, sets_with_rir: 4 },
      { session_id: 3, on: "2026-11-27", in_window: true, mark_value: 97.5, mark_reps: null, without_rir: true, best_load_kg: 80, best_load_reps: 7, avg_rir: null, working_sets: 4, sets_with_rir: 0 },
      { session_id: 4, on: "2026-12-04", in_window: true, mark_value: 95, mark_reps: null, without_rir: false, best_load_kg: 77.5, best_load_reps: 8, avg_rir: 1.5, working_sets: 4, sets_with_rir: 4 },
    ],
  },
  options: [
    { code: "review-load", destination: "history", target_id: "barbell-bench-press" },
    { code: "review-reps", destination: null, target_id: null },
    { code: "review-technique", destination: "library", target_id: "barbell-bench-press" },
    { code: "review-recovery", destination: null, target_id: null },
    { code: "review-volume", destination: "plan", target_id: null },
  ],
  confidence: { level: "low", reasons: ["few-data", "estimated-values"], data_used: 4, minimum: 3, version: 1 },
  question: null,
  evidence_key: "w:2,3,4|b:100",
};

export const VOLUME: RuleRecommendation = {
  key: "volume-deficit:back",
  rule: { id: "volume-deficit", version: 1, params: params("volume-deficit") },
  subject: { kind: "muscle-group", ref_id: "back", side: "none", name: "Espalda" },
  evidence: {
    rule: "volume-deficit",
    group_id: "back",
    reference: "target",
    weeks: [
      { week_start: "2026-11-23", done_direct: 6, done_indirect: 3, reference_sets: 10, deficit: 4 },
      { week_start: "2026-11-30", done_direct: 7, done_indirect: 2.5, reference_sets: 10, deficit: 3 },
    ],
    alternatives: [
      { exercise_id: "lat-pulldown", name: "Jalón al pecho", preferred: true },
      { exercise_id: "seated-cable-row", name: "Remo sentado en polea", preferred: false },
    ],
  },
  options: [
    { code: "add-sets-to-existing", destination: "plan", target_id: null },
    { code: "add-exercise", destination: "library", target_id: "back" },
    { code: "keep-volume", destination: null, target_id: null },
  ],
  confidence: { level: "moderate", reasons: ["few-data"], data_used: 2, minimum: 2, version: 1 },
  question: null,
  evidence_key: "back|4,3",
};

export const RECOVERY: RuleRecommendation = {
  key: "recovery-decline:recovery",
  rule: { id: "recovery-decline", version: 1, params: params("recovery-decline") },
  subject: { kind: "global", ref_id: "recovery", side: "none", name: "" },
  evidence: {
    rule: "recovery-decline",
    window_days: 28,
    series: [
      {
        key: "assessment:grip-strength:right",
        source: "assessment",
        ref_id: "grip-strength",
        name: "Prensión manual",
        side: "right",
        unit: "kg",
        direction: "higher-better",
        step_si: 0.1,
        declines: 2,
        threshold_source: null,
        points: [pt("2026-11-10", 46, false), pt("2026-11-24", 44, true), pt("2026-12-08", 42, true)],
      },
      {
        key: "training:barbell-squat",
        source: "training",
        ref_id: "barbell-squat",
        name: "Sentadilla con barra",
        side: "none",
        unit: "kg",
        direction: "higher-better",
        step_si: 2.5,
        declines: 2,
        threshold_source: null,
        points: [pt("2026-11-20", 130, false), pt("2026-11-27", 127.5, true), pt("2026-12-04", 125, true)],
      },
    ],
    sessions: [
      { session_id: 10, on: "2026-12-01", cancelled: false, working_sets: 16, avg_rir: 1, avg_rir_target: 2, rest_days_before: null, avg_rest_s: 140, pain_reported: false },
      { session_id: 11, on: "2026-12-04", cancelled: false, working_sets: 18, avg_rir: 0.5, avg_rir_target: 2, rest_days_before: 3, avg_rest_s: null, pain_reported: true },
    ],
  },
  options: [
    { code: "review-sleep-and-stress", destination: null, target_id: null },
    { code: "review-recent-sessions", destination: "history", target_id: null },
    { code: "consider-lighter-week", destination: "plan", target_id: null },
    { code: "see-professional-if-symptoms", destination: null, target_id: null },
  ],
  confidence: { level: "low", reasons: ["no-reliability"], data_used: 2, minimum: 2, version: 1 },
  question: "fatigue",
  evidence_key: "grip|squat",
};

export const SIDES: RuleRecommendation = {
  key: "side-difference:single-leg-hop",
  rule: { id: "side-difference", version: 1, params: params("side-difference") },
  subject: { kind: "metric", ref_id: "single-leg-hop", side: "none", name: "Salto a una pierna" },
  evidence: {
    rule: "side-difference",
    metric_id: "single-leg-hop",
    unit: "cm",
    direction: "higher-better",
    step_si: 0.01,
    pairs: [
      { on: "2026-10-01", right: 1.5, left: 1.4, diff_abs: 0.1, diff_pct: 7 },
      { on: "2026-11-01", right: 1.52, left: 1.36, diff_abs: 0.16, diff_pct: 11 },
      { on: "2026-12-01", right: 1.55, left: 1.35, diff_abs: 0.2, diff_pct: 13 },
    ],
    diff_trend: "widening",
    verdict: "unknown",
    threshold_source: null,
  },
  options: [
    { code: "compare-side-trends", destination: "assessment", target_id: "single-leg-hop" },
    { code: "retest-standardized", destination: null, target_id: null },
    { code: "see-professional-if-symptoms", destination: null, target_id: null },
  ],
  confidence: { level: "moderate", reasons: ["no-reliability"], data_used: 3, minimum: 2, version: 1 },
  question: null,
  evidence_key: "slh|2026-12-01",
};

export const GOAL: RuleRecommendation = {
  key: "goal-stalled:7",
  rule: { id: "goal-stalled", version: 1, params: params("goal-stalled") },
  subject: { kind: "goal", ref_id: "7", side: "none", name: "L-sit" },
  evidence: {
    rule: "goal-stalled",
    goal_id: 7,
    kind: "skill",
    created_on: "2026-10-01",
    window_from: "2026-11-12",
    last_progress_on: "2026-11-01",
    stages: [
      { position: 1, name: "L-sit con piernas recogidas", criterion_kind: "seconds", criterion_value: 10, reached_on: "2026-11-01" },
      { position: 2, name: "L-sit de 10 segundos", criterion_kind: "seconds", criterion_value: 10, reached_on: null },
    ],
    entries_in_window: 4,
    best_value: 7,
    unit: null,
    step_si: null,
    current_si: null,
    target_si: null,
    next_step: { kind: "intermediate", stage_name: "L-sit de 10 segundos", value: 9, criterion_kind: "seconds" },
  },
  options: [
    { code: "add-intermediate-stage", destination: "goal", target_id: "7" },
    { code: "review-progression", destination: "goal", target_id: "7" },
  ],
  confidence: { level: "moderate", reasons: ["few-data"], data_used: 4, minimum: 3, version: 1 },
  question: null,
  evidence_key: "7|4|7",
};

export const POWER: RuleRecommendation = {
  key: "power-decline:assessment:cmj:none",
  rule: { id: "power-decline", version: 1, params: params("power-decline") },
  subject: { kind: "metric", ref_id: "assessment:cmj:none", side: "none", name: "Salto con contramovimiento" },
  evidence: {
    rule: "power-decline",
    series: {
      key: "assessment:cmj:none",
      source: "assessment",
      ref_id: "cmj",
      name: "Salto con contramovimiento",
      side: "none",
      unit: "cm",
      direction: "higher-better",
      step_si: 0.001,
      declines: 2,
      threshold_source: "Markovic et al. 2004",
      points: [
        pt("2026-10-20", 0.4, false, {
          conditions: { local_time: "18:00", warmup_done: true, surface_or_equipment: "Tarima", sleep_quality: null, hard_training_24h: false, discomfort: null, discomfort_area: null, notes: null },
        }),
        pt("2026-11-20", 0.38, true, {
          verdict: "beyond",
          conditions: { local_time: "09:00", warmup_done: false, surface_or_equipment: "Césped", sleep_quality: null, hard_training_24h: true, discomfort: null, discomfort_area: null, notes: null },
        }),
        pt("2026-12-09", 0.36, true, { verdict: "beyond" }),
      ],
    },
    strength: [{ exercise_id: "barbell-squat", name: "Sentadilla con barra", first_kg: 120, last_kg: 125, change: "improved" }],
  },
  options: [
    { code: "retest-standardized", destination: "assessment", target_id: "cmj" },
    { code: "review-rest-before-test", destination: null, target_id: null },
    { code: "compare-with-strength", destination: "history", target_id: null },
  ],
  confidence: { level: "low", reasons: ["conditions-differ"], data_used: 3, minimum: 3, version: 1 },
  question: null,
  evidence_key: "cmj|3",
};

export const ALL_RECS = [STAGNATION, VOLUME, RECOVERY, SIDES, GOAL, POWER];

export function view(items: RuleRecommendation[], extra: Partial<RecommendationsView> = {}): RecommendationsView {
  const ids = new Set(items.map((r) => r.rule.id));
  return {
    computed_on: "2026-12-10",
    items,
    hidden: 0,
    coverage: (["exercise-stagnation", "volume-deficit", "recovery-decline", "side-difference", "goal-stalled", "power-decline"] as const).map((rule_id) => ({
      rule_id,
      status: ids.has(rule_id) ? "triggered" : items.length ? "nothing-detected" : "missing-data",
    })),
    settings: SETTINGS,
    specs: SPECS,
    volume_targets: [{ group_id: "back", weekly_direct_sets: 10 }],
    ...extra,
  };
}
