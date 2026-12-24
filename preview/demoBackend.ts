// Demo backend for the browser preview (not part of the app build).
// It joins the fakes the UI tests already use, so every screen has simulated data.
// All values are fake: not from a person or a study.
import metricsJson from "../data/assessments/metrics.json";
import sourcesJson from "../data/assessments/sources.json";
import type { AssessmentLibrary } from "../src/ipc/bindings/AssessmentLibrary";
import type { Report } from "../src/ipc/bindings/Report";
import type { ReportMeta } from "../src/ipc/bindings/ReportMeta";
import { dashboard, musclePerformance } from "../src/test/dashboardFixtures";
import { mockBackend, PROFILE } from "../src/test/fixtures";
import { completedSummary, GOAL_CATALOG, lsitDetail, lsitSummary, sprintDetail, sprintSummary } from "../src/test/goalsFixtures";
import { mockPlanState } from "../src/test/planFixtures";
import { ALL_RECS, SETTINGS, view } from "../src/test/recommendations";
import annualJson from "../src/test/reports/annual.json";
import monthlyJson from "../src/test/reports/monthly.json";
import { ANALYSIS, BATCH, DUPS_CLEAN, INTEGRATIONS, NIGHT, RESULT, SLEEP_BATCH } from "../src/test/importsFixtures";
import { mockMarks, SAMPLE_WORKOUTS } from "../src/test/marksFixtures";
import { mockWorkoutState } from "../src/test/workoutFixtures";

type Handler = (a: Record<string, unknown>) => unknown;

const LIB: AssessmentLibrary = {
  catalog: {
    version: metricsJson.version,
    metrics: metricsJson.metrics as unknown as AssessmentLibrary["catalog"]["metrics"],
    sources: sourcesJson.sources as unknown as AssessmentLibrary["catalog"]["sources"],
  },
  custom: [],
  stop_text: "Detén la prueba ante dolor, mareo, dolor u opresión en el pecho.",
  referral_text: "Te recomendamos consultar con un profesional sanitario antes de hacer pruebas de alta intensidad.",
};

const MONTHLY = monthlyJson as unknown as Report;
const ANNUAL = annualJson as unknown as Report;
const meta = (id: number, r: Report): ReportMeta => ({
  id, kind: r.kind, period: r.period, generated_at: r.generated_at, format_version: r.format_version, metric_version: r.metric_version,
});

const byHand = (id: number, exercise_id: string, on: string, load_kg: number | null, reps: number | null, duration_s: number | null) => ({
  id, exercise_id, performed_at: `${on}T11:00:00Z`, performed_on: on, load_kg, reps, duration_s, rir: null,
});
const DEMO_WORKOUTS = {
  ...SAMPLE_WORKOUTS,
  "barbell-back-squat": [["2026-10-20T17:00:00Z", 80, 8, 100], ["2026-11-05T17:00:00Z", 90, 6, 107.5], ["2026-11-24T17:00:00Z", 100, 5, 115]] as [string, number, number, number][],
  "front-plank": [["2026-11-01T17:00:00Z", null, 40], ["2026-11-18T17:00:00Z", null, 60]] as [string, null, number][],
};
const DEMO_MARKS = [
  byHand(1, "barbell-bench-press", "2026-12-09", 70, 5, null),
  byHand(2, "pull-up", "2026-12-06", 15, 5, null),
  byHand(3, "front-plank", "2026-12-02", null, null, 90),
];

export type DemoOptions = { onboarding?: boolean; empty?: boolean; activeWorkout?: boolean };

export function installDemoBackend(opts: DemoOptions = {}) {
  const plan = mockPlanState({ withPlan: !opts.empty, today: "2026-12-10" });
  const workout = mockWorkoutState();
  const h = workout.handlers;
  if (!opts.empty) {
    // Two finished workouts for the history.
    for (const day of ["2026-12-04", "2026-12-08"]) {
      h.start_workout!({ input: { type: "routine", routine_id: 1 }, today: day });
      for (const ex of workout.state.session!.exercises)
        for (const s of ex.sets)
          h.complete_workout_set!({ setId: s.id, input: { load: 60, unit: "kg", reps: 8, duration_s: null, rir: 2, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false } });
      h.finish_workout!({ confirmed: true });
    }
    if (opts.activeWorkout) h.start_workout!({ input: { type: "routine", routine_id: 1 }, today: "2026-12-10" });
  }
  const reports = new Map<number, Report>(opts.empty ? [] : [[1, MONTHLY], [2, ANNUAL]]);
  let recs = opts.empty ? [] : [...ALL_RECS];
  let readiness: unknown = null;

  const extra: Record<string, Handler> = {
    ...plan.handlers,
    ...h,
    ...mockMarks(opts.empty ? {} : { workouts: DEMO_WORKOUTS, marks: DEMO_MARKS }).handlers,
    get_dashboard: () => {
      const d = dashboard();
      if (!opts.empty) return d;
      const dimensions = d.dimensions.map((x) => ({ ...x, subdimensions: x.subdimensions.map((s) => ({ ...s, cards: [] })) }));
      return { ...d, dimensions, summary: { ...d.summary, improved: [], maintained: [], worsened: [], neutral_changes: [], targets_near: [] } };
    },
    get_muscle_performance: (a) => musclePerformance(a.muscleId as string),
    get_goal_catalog: () => GOAL_CATALOG,
    get_app_preferences: () => ({ online_videos: true }),
    save_app_preferences: (a) => a.input,
    // The player page only exists in the app.
    get_tutorial_url: () => "about:blank",
    open_tutorial_in_browser: () => null,
    list_goals: () => (opts.empty ? [] : [lsitSummary(3), sprintSummary(), completedSummary()]),
    get_goal: (a) => (a.goalId === 2 ? sprintDetail() : lsitDetail(3)),
    list_reports: () => [...reports].map(([id, r]) => meta(id, r)).reverse(),
    get_report: (a) => reports.get(a.reportId as number),
    generate_monthly_report: () => (reports.set(7, MONTHLY), meta(7, MONTHLY)),
    generate_annual_report: () => (reports.set(8, ANNUAL), meta(8, ANNUAL)),
    delete_report: (a) => (reports.delete(a.reportId as number), null),
    export_report: () => ({ saved: "informe.pdf" }),
    get_recommendations: () => view(recs),
    decide_recommendation: (a) => {
      const input = a.input as { key: string };
      recs = recs.filter((r) => r.key !== input.key);
      return null;
    },
    get_recommendation_feedback: () => ({ decisions: [], total: 0, page: 0, usefulness: [], restorable: [] }),
    save_recommendation_settings: (a) => a.settings ?? SETTINGS,
    save_volume_targets: () => null,
    get_assessment_library: () => LIB,
    get_readiness_check: () => readiness,
    submit_readiness_check: (a) => (readiness = { checked_on: a.today, flagged: a.flagged, outcome: "clear" }),
    get_metric_history: (a) => ({ metric: LIB.catalog.metrics.find((m) => m.id === a.metricId), measurements: [], threshold: null, latest: [] }),
    pick_import_file: () => ({
      ...ANALYSIS,
      adapter_id: "apple_health_export",
      adapter_label: "Apple Health (exportación)",
      file_name: "export.zip",
      notices: ["37 registros son de tipos que Body OS no importa y se han omitido."],
      kinds: [...ANALYSIS.kinds, { kind: "sleep", rows: 30n, records: 30n, daily: false }],
    }),
    check_import_duplicates: () => DUPS_CLEAN,
    confirm_import: () => RESULT,
    cancel_import: () => null,
    list_import_batches: () => [SLEEP_BATCH, BATCH],
    list_imported_sleep: () => [NIGHT],
    get_imported_series: () => ({ kind: "body_mass", unit: "kg", daily: false, points: [] }),
    list_imported_activities: () => [],
    list_integrations: () => INTEGRATIONS,
    compare_assessment_months: (a) => ({ month_a: a.monthA, month_b: a.monthB, rows: [] }),
  };
  return mockBackend(
    {
      profile: opts.onboarding ? null : PROFILE,
      selection: opts.empty ? [] : ["quadriceps", "pectoralis-major", "latissimus-dorsi"],
    },
    extra,
  );
}
