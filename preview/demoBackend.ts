// Demo backend for the browser preview (not part of the app build).
// It joins the fakes the UI tests already use, so every screen has simulated data.
// All values are fake: not from a person or a study.
import metricsJson from "../data/assessments/metrics.json";
import sourcesJson from "../data/assessments/sources.json";
import type { AssessmentLibrary } from "../src/ipc/bindings/AssessmentLibrary";
import type { Report } from "../src/ipc/bindings/Report";
import type { ReportMeta } from "../src/ipc/bindings/ReportMeta";
import { COPIES, copiesHandlers } from "../src/test/copiesFixtures";
import { dashboard, musclePerformance } from "../src/test/dashboardFixtures";
import { mockBackend, PROFILE } from "../src/test/fixtures";
import { mockFoodState, NEEDS_SETUP } from "../src/test/foodFixtures";
import { LEARN_NEEDS_SETUP, mockLearnState } from "../src/test/learnFixtures";
import { TOOLS } from "../src/test/learnToolsFixtures";
import { MUSIC } from "../src/test/workshopFixtures";
import { completedSummary, GOAL_CATALOG, lsitDetail, lsitSummary, sprintDetail, sprintSummary } from "../src/test/goalsFixtures";
import { mockPadelState } from "../src/test/padelFixtures";
import { mockPlanState } from "../src/test/planFixtures";
import { ALL_RECS, SETTINGS, view } from "../src/test/recommendations";
import annualJson from "../src/test/reports/annual.json";
import monthlyJson from "../src/test/reports/monthly.json";
import { CALENDAR_SOURCE, CONNECTED, externalEvent, mockCalendarState } from "../src/test/calendarFixtures";
import { ANALYSIS, BATCH, DUPS_CLEAN, INTEGRATIONS, NIGHT, RESULT, SLEEP_BATCH } from "../src/test/importsFixtures";
import { mockMarks, SAMPLE_WORKOUTS } from "../src/test/marksFixtures";
import { mockWeekState } from "../src/test/weekFixtures";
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

/** Breakfast, lunch and dinner of each day of the week. */
const MEALS = [
  ["overnight-oats-kiwi", "chicken-tikka-bowl", "salmon-avocado-salad"],
  ["ricotta-fig-toast", "lentil-tomato-egg-salad", "mussels-tomato"],
  ["pancakes-buckwheat-berries", "beef-bolognese", "roasted-tomato-soup"],
  ["overnight-oats-kiwi", "salmon-teriyaki-plate", "chickpea-cod-stew"],
  ["toast-tuna-avocado", "white-bean-chorizo-stew", "shrimp-mango-bowl"],
  ["breakfast-burrito", "greek-lamb-bowl", "caprese-farro-salad"],
  ["pancakes-buckwheat-berries", "tuna-poke-bowl", "mushroom-barley-bowl"],
];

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

export type DemoOptions = { onboarding?: boolean; empty?: boolean; activeWorkout?: boolean; broken?: boolean; noAccess?: boolean; padel?: boolean; food?: "off" | "adopt"; learn?: "off" | "adopt"; music?: number };

export function installDemoBackend(opts: DemoOptions = {}) {
  const plan = mockPlanState({ withPlan: !opts.empty, today: "2026-12-10" });
  const day = (n: number) => `2026-12-${String(7 + n).padStart(2, "0")}`;
  const food = mockFoodState(
    opts.food || opts.empty
      ? { state: { ...NEEDS_SETUP, adoptable: opts.food === "adopt" } }
      : {
          reviews: [],
          meals: MEALS.flatMap((ids, n) => ids.map((id, slot): [string, number, string, "completed" | "skipped" | "planned"] => [day(n), slot, id, n < 3 || (n === 3 && slot === 0) ? (n === 1 && slot === 2 ? "skipped" : "completed") : "planned"])),
        },
  );
  if (!opts.empty)
    plan.handlers.add_calendar_entry!({ entry: { date: day(5), kind: "sport", routine_id: null, title: "Pádel", planned_duration_s: 5400, note: null } });
  const learn = mockLearnState(
    opts.learn || opts.empty
      ? { state: { ...LEARN_NEEDS_SETUP, adoptable: opts.learn === "adopt" } }
      : {
          music: opts.music,
          pending: ["en-15-food", "en-16-home-routine", "hi-02-05"],
          blocks: [
            { date: day(0), domain_id: "english", start_min: 1155, status: "done" },
            { date: day(1), domain_id: "rhetoric", start_min: 1110, status: "done" },
            { date: day(2), domain_id: "history", start_min: 1200, status: "skipped" },
            { date: day(3), domain_id: "english", start_min: 1200 },
            { date: day(4), domain_id: "history", start_min: 1050, duration_min: 20 },
            { date: day(5), domain_id: null, title: "Vídeo de Roma", duration_min: 45 },
            ...(opts.music === undefined ? [] : [{ date: day(3), domain_id: MUSIC.id, start_min: 1140, duration_min: 60 }]),
          ],
        },
  );
  if (!opts.learn && !opts.empty) {
    learn.tools.video = { ...TOOLS.video, running: false, positionSeconds: 312 };
    learn.tools.followUps.push({ ...TOOLS.followUp.followUp, dueOn: "2026-12-10" });
  }
  const firstSession = plan.state.entries[0]?.id ?? null;
  const week = mockWeekState(
    plan,
    opts.empty
      ? []
      : [
          { date: day(0), start_min: 1080, duration_min: 60, theme_id: 1, title: null, calendar_entry_id: firstSession },
          { date: day(4), start_min: 1110, duration_min: 90, theme_id: 4, title: "Tarde de juegos" },
          { date: day(6), start_min: 660, duration_min: 75, theme_id: 2, title: "Cocinar para tres días" },
          { date: day(3), start_min: 1110, duration_min: 60, theme_id: 1, title: null, calendar_entry_id: plan.state.entries.find((e) => e.date === day(3))?.id ?? null },
        ],
    food,
    learn,
  );
  if (opts.padel) plan.state.entries = plan.state.entries.filter((e) => e.date !== day(3));
  const padel = mockPadelState(plan, week, "2026-12-10", opts.empty ? [] : [
    { date: day(5), start_min: 600, opponents: "Ana y Luis", description: "Con Marta, en las pistas del río" },
    { date: day(-1), opponents: "Bea y Carlos" },
    { date: day(-5), start_min: 1140, opponents: "Ana y Luis", description: "Con Marta. Mucho viento, pero buen partido.", result: { outcome: null, sets: [{ own: 6, theirs: 4 }, { own: 3, theirs: 6 }, { own: 7, theirs: 5 }] } },
    { date: day(-12), result: { outcome: "lost", sets: [] } },
    ...(opts.padel ? [{ date: day(3), start_min: 1140, opponents: "Ana y Luis" }] : []),
  ]);
  week.state.themes[2]!.weekly_goal_min = 180;
  const calendar = mockCalendarState(opts.empty ? {} : { ...CONNECTED, target_id: "own", read_ids: ["work", "days"], last_sync_at: "2026-12-10T12:19:00Z", ...(opts.noAccess ? { access: "not_asked" } : {}) });
  if (opts.noAccess) week.state.externalStatus = "failed";
  else if (!opts.empty) {
    week.state.externalStatus = "ready";
    week.state.external = [
      externalEvent({ date: day(1), start_min: 600 }),
      externalEvent({ date: day(3), start_min: 570, duration_min: 90, title: "Revisión del trimestre" }),
      externalEvent({ date: day(4), start_min: 1140, duration_min: 45, title: "Dentista", busy: false }),
      externalEvent({ date: day(1), all_day: true, title: "Inmaculada Concepción", calendar: "Festivos" }),
    ];
  }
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
    ...week.handlers,
    ...padel.handlers,
    ...calendar.handlers,
    ...food.handlers,
    ...learn.handlers,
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
    ...copiesHandlers(opts.onboarding ? { ...COPIES, copies: [], media: { files: 0, bytes: 0 } } : opts.broken ? { ...COPIES, closed: ["body"] } : COPIES),
    // Long enough to see that nothing else can be used meanwhile.
    restore_full_copy: () => new Promise((done) => setTimeout(() => done({ restarting: Boolean(opts.broken) }), 4000)),
    ...(opts.broken && {
      get_user_profile: () => {
        throw { kind: "unavailable", field: null, message: "No se ha podido abrir la base de datos local." };
      },
    }),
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
      notices: ["37 registros son de tipos que Plan OS no importa y se han omitido."],
      kinds: [...ANALYSIS.kinds, { kind: "sleep", rows: 30n, records: 30n, daily: false }],
    }),
    check_import_duplicates: () => DUPS_CLEAN,
    confirm_import: () => RESULT,
    cancel_import: () => null,
    list_import_batches: () => [SLEEP_BATCH, BATCH],
    list_imported_sleep: () => [NIGHT],
    get_imported_series: () => ({ kind: "body_mass", unit: "kg", daily: false, points: [] }),
    list_imported_activities: () => [],
    list_integrations: () => [CALENDAR_SOURCE, ...INTEGRATIONS],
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
