// Dashboard data shaped exactly like `get_dashboard` returns it (types from ts-rs).
import type { DashboardView } from "../ipc/bindings/DashboardView";
import type { MetricCard } from "../ipc/bindings/MetricCard";
import type { MusclePerformance } from "../ipc/bindings/MusclePerformance";
import type { RegionStatus } from "../ipc/bindings/RegionStatus";
import type { SeriesPoint } from "../ipc/bindings/SeriesPoint";
import type { DimensionId } from "../ipc/bindings/DimensionId";
import { CATALOG } from "./fixtures";

export const pt = (on: string, value: number, estimated = false): SeriesPoint => ({ on, at: `${on}T09:00:00Z`, value, estimated });

export function card(over: Partial<MetricCard> & Pick<MetricCard, "key" | "ref_id" | "name">): MetricCard {
  return {
    source: "assessment",
    side: "none",
    dimension: "speed-agility",
    subdimension: "sprint",
    display_unit: "s",
    direction: "lower-better",
    evidence_class: "personal",
    points: [],
    total_points: 0,
    current: null,
    previous: null,
    change: null,
    best: null,
    classification: "not-measured",
    verdict: "unknown",
    threshold: null,
    trend: null,
    target: null,
    period_compare: null,
    other_sources_excluded: false,
    display_step_si: 0.01,
    threshold_source: null,
    ...over,
  };
}

const sprint = card({
  key: "assessment:sprint-10m:none",
  ref_id: "sprint-10m",
  name: "Sprint 10 m",
  points: [pt("2026-10-01", 1.95), pt("2026-11-01", 1.9), pt("2026-12-01", 1.93)],
  total_points: 3,
  current: pt("2026-12-01", 1.93),
  previous: pt("2026-11-01", 1.9),
  change: { abs: 0.03, pct: 2 },
  best: pt("2026-11-01", 1.9),
  classification: "worsened",
  verdict: "beyond",
  // Test-only threshold (not a real study value).
  threshold: { statistic: "sem", datum: 0.007, mdc95: 0.0194, relative: false, population: "Población de prueba", source_id: "test-source" },
  threshold_source: "Fuente de prueba 2000",
  period_compare: { previous: pt("2026-08-01", 1.97), current: pt("2026-12-01", 1.93), diff: -0.04, verdict: "beyond" },
});

const waist = card({
  key: "assessment:waist-circumference:none",
  ref_id: "waist-circumference",
  name: "Perímetro de cintura",
  dimension: "body-composition",
  subdimension: "waist",
  display_unit: "cm",
  direction: "neutral",
  points: [pt("2026-12-01", 0.82)],
  total_points: 1,
  current: pt("2026-12-01", 0.82),
  classification: "insufficient-data",
});

const weight = card({
  key: "assessment:body-mass:none",
  ref_id: "body-mass",
  name: "Peso",
  dimension: "body-composition",
  subdimension: "weight",
  display_unit: "kg",
  display_step_si: 0.1,
  direction: "neutral",
  points: [pt("2026-11-01", 78), pt("2026-12-09", 74)],
  total_points: 2,
  current: pt("2026-12-09", 74),
  previous: pt("2026-11-01", 78),
  change: { abs: -4, pct: -5 },
  classification: "improved",
  target: {
    target: { id: 1, kind: "assessment", ref_id: "body-mass", side: "none", value_si: 73, baseline_si: 78, due_date: "2027-03-30", created_at: "2026-11-02T10:00:00Z", archived_at: null },
    state: "near",
    progress_pct: 80,
  },
});

const bench = card({
  key: "training:barbell-bench-press",
  source: "training",
  ref_id: "barbell-bench-press",
  name: "Press de banca con barra",
  dimension: "muscular",
  subdimension: "strength",
  display_unit: "kg",
  display_step_si: 2.5,
  direction: "higher-better",
  evidence_class: "estimate",
  points: [pt("2026-11-09", 92.5, true), pt("2026-11-16", 95, true), pt("2026-11-23", 97.5, true), pt("2026-11-30", 100, true)],
  total_points: 4,
  current: pt("2026-11-30", 100, true),
  previous: pt("2026-11-23", 97.5, true),
  change: { abs: 2.5, pct: 3 },
  best: pt("2026-11-30", 100, true),
  classification: "improved",
  trend: { sessions: 4, recent_best: 100, earlier_best: 92.5 },
});

const vo2 = card({
  key: "assessment:vo2max-lab:none",
  ref_id: "vo2max-lab",
  name: "VO2max de laboratorio",
  dimension: "cardiorespiratory",
  subdimension: "vo2max",
  display_unit: "ml-kg-min",
  direction: "higher-better",
  evidence_class: "validated",
});

const dims: { id: DimensionId; name: string; name_en: string; subs: [string, string, boolean, MetricCard[]][] }[] = [
  { id: "muscular", name: "Condición muscular", name_en: "Muscular fitness", subs: [["strength", "Fuerza", true, [bench]], ["hypertrophy", "Hipertrofia y medidas", false, []]] },
  { id: "cardiorespiratory", name: "Condición cardiorrespiratoria", name_en: "Cardiorespiratory fitness", subs: [["vo2max", "VO2max", true, [vo2]]] },
  { id: "speed-agility", name: "Velocidad y agilidad", name_en: "Speed & agility", subs: [["sprint", "Sprint", true, [sprint]], ["reactivity", "Reactividad", false, []]] },
  { id: "mobility-balance", name: "Movilidad y equilibrio", name_en: "Mobility & balance", subs: [["balance", "Equilibrio", false, []]] },
  { id: "body-composition", name: "Composición corporal", name_en: "Body composition", subs: [["weight", "Peso", true, [weight]], ["waist", "Cintura", true, [waist]]] },
];

export function regions(over: Record<string, Partial<RegionStatus>> = {}): RegionStatus[] {
  return CATALOG.regions.map((r) => ({
    region_id: r.id,
    muscle_id: r.muscle_id,
    activity: "unselected",
    trend: null,
    trend_reason: null,
    reference_exercise_id: null,
    sessions: 0,
    ...over[r.id],
  }));
}

export function dashboard(): DashboardView {
  const item = (c: MetricCard) => ({ card_key: c.key, name: c.name, dimension: c.dimension, display_unit: c.display_unit, from: c.previous, to: c.current, verdict: c.verdict, trend: c.trend });
  return {
    period: { kind: "three-months", from: "2026-09-10", to: "2026-12-10" },
    previous_period: { kind: "three-months", from: "2026-06-10", to: "2026-09-09" },
    dimensions: dims.map((d) => ({
      id: d.id,
      name: d.name,
      name_en: d.name_en,
      subdimensions: d.subs.map(([id, name, in_catalog, cards]) => ({ id, name, in_catalog, cards })),
    })),
    summary: {
      improved: [item(bench), item(weight)],
      maintained: [],
      worsened: [item(sprint)],
      neutral_changes: [],
      not_measured: [
        { dimension: "cardiorespiratory", subdimension: "vo2max", subdimension_name: "VO2max", metric_id: "vo2max-lab", name: "VO2max de laboratorio", card_key: "assessment:vo2max-lab:none" },
        { dimension: "speed-agility", subdimension: "reactivity", subdimension_name: "Reactividad", metric_id: null, name: "Reactividad", card_key: null },
      ],
      targets_near: [{ card_key: weight.key, name: weight.name, display_unit: "kg", status: weight.target!, current: weight.current }],
    },
    regions: regions({
      "pectoralis-major-sternocostal": { activity: "trained", trend: "improving", reference_exercise_id: "barbell-bench-press", sessions: 4 },
      "pectoralis-major-clavicular": { activity: "trained", trend: "improving", reference_exercise_id: "barbell-bench-press", sessions: 4 },
      soleus: { activity: "selected-untrained" },
      quadriceps: { activity: "assessed", trend: "stalled", sessions: 5 },
      "biceps-brachii": { activity: "trained", trend: "insufficient", trend_reason: "no-reference" },
    }),
    meta: { metric_version: 1, near_target_pct: 80 },
  };
}

export const musclePerformance = (muscle: string): MusclePerformance => ({
  muscle_id: muscle,
  period: { kind: "three-months", from: "2026-09-10", to: "2026-12-10" },
  exercises:
    muscle === "pectoralis-major"
      ? [{ muscle_id: muscle, exercise_id: "barbell-bench-press", role: "reference", alternative_for: null, started_at: "2026-11-01T10:00:00Z" }]
      : [],
  weeks:
    muscle === "pectoralis-major"
      ? [
          { week_start: "2026-11-23", done_direct: 3, done_indirect: 0, planned_direct: 9, planned_indirect: 0 },
          { week_start: "2026-11-30", done_direct: 6, done_indirect: 0, planned_direct: 9, planned_indirect: 0 },
        ]
      : [{ week_start: "2026-11-30", done_direct: 0, done_indirect: 0, planned_direct: null, planned_indirect: null }],
  reference_exercise_id: muscle === "pectoralis-major" ? "barbell-bench-press" : null,
  reference:
    muscle === "pectoralis-major"
      ? {
          exercise_id: "barbell-bench-press",
          external_load: true,
          kind: "load",
          increment_kg: 2.5,
          enough_for_trend: false,
          metric_version: 1,
          points: [
            ["2026-11-23T10:00:00Z", 97.5],
            ["2026-11-30T10:00:00Z", 100],
          ].map(([at, v], i) => ({
            session_id: i + 1,
            mark_id: null,
            started_at: at as string,
            e1rm_kg: v as number,
            e1rm_without_rir: false,
            e1rm_excluded: null,
            best_load_kg: 85,
            best_load_reps: 5,
            max_reps: 5,
            max_duration_s: null,
            total_reps: 15,
            working_sets: 3,
          })),
        }
      : null,
  assessments:
    muscle === "pectoralis-major"
      ? [
          {
            metric_id: "bench-press-e1rm",
            name: "1RM estimado en press de banca",
            side: "none",
            display_unit: "kg",
            evidence_class: "estimate",
            latest: pt("2026-11-20", 102.5, true),
            display_step_si: 2.5,
          },
        ]
      : [],
  targets:
    muscle === "pectoralis-major"
      ? [
          {
            name: "1RM estimado · Press de banca con barra",
            display_unit: "kg",
            display_step_si: 2.5,
            status: {
              target: {
                id: 3,
                kind: "exercise-e1rm",
                ref_id: "barbell-bench-press",
                side: "none",
                value_si: 110,
                baseline_si: 92.5,
                due_date: null,
                created_at: "2026-11-01T10:00:00Z",
                archived_at: null,
              },
              state: "in-progress",
              progress_pct: 43,
            },
          },
        ]
      : [],
});
