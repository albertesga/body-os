// Test data for the goals screen (mockIPC). Fake values, not from a person or a study.
import skillsJson from "../../data/goals/skills.json";
import type { GoalCatalog } from "../ipc/bindings/GoalCatalog";
import type { GoalDetail } from "../ipc/bindings/GoalDetail";
import type { GoalStage } from "../ipc/bindings/GoalStage";
import type { GoalSummary } from "../ipc/bindings/GoalSummary";
import type { GoalPhaseView } from "../ipc/bindings/GoalPhaseView";
import type { GoalRemaining } from "../ipc/bindings/GoalRemaining";

export const GOAL_CATALOG = skillsJson as unknown as GoalCatalog;

const lsit = GOAL_CATALOG.skills.find((s) => s.id === "l-sit")!;

export function lsitStages(reached: number): GoalStage[] {
  return lsit.stages.map((s, i) => ({
    id: 100 + i,
    position: i + 1,
    name: s.name.es,
    criterion: s.criterion,
    reached_at: i < reached ? `2026-11-0${i + 1}T10:00:00Z` : null,
  }));
}

const NO_ESTIMATE = { status: "not-enough-data", days_per_phase: null, days_left: null, weeks_left: null, after_due: false } as const;

export function lsitRemaining(reached: number): GoalRemaining {
  return {
    current_phase: reached < 6 ? reached + 1 : null,
    total_phases: 6,
    phases_left: 6 - reached,
    left_si: null,
    estimate: reached === 6 ? { ...NO_ESTIMATE, status: "done" } : NO_ESTIMATE,
  };
}

/** Phases of the L-sit fixture with the catalog plan; support doses are fake. */
export function lsitPhases(reached: number, best: number | null = null): GoalPhaseView[] {
  return lsitStages(reached).map((st, i) => {
    const def = lsit.stages[i]!;
    const state = st.reached_at ? "reached" : i === reached ? "current" : "pending";
    const crit = st.criterion;
    const withBest = state === "current" && crit !== null && best !== null;
    return {
      phase: {
        key: { type: "stage", stage_id: st.id },
        position: st.position,
        name: st.name,
        state,
        reached_at: st.reached_at,
        criterion: crit,
        from_si: null,
        to_si: null,
        best: withBest ? best : null,
        left: state === "reached" ? (crit ? 0 : null) : withBest ? Math.max(0, crit!.value - best!) : null,
        pct: state === "reached" ? 100 : withBest ? Math.round((best! / crit!.value) * 100) : null,
      },
      practice: {
        item: { id: 500 + i * 10, role: "practice", exercise_id: null, name: null, dose: def.plan.practice.dose, rir_target: null, cues: def.plan.practice.cues, basis: "catalog", updated_at: "2026-11-01T09:00:00Z" },
        name: st.name,
        basis_text: "Pauta orientativa, sin referencia verificada",
      },
      support: def.plan.support.map((sup, j) => ({
        item: {
          id: 501 + i * 10 + j,
          role: "support",
          exercise_id: sup.exercise_id,
          name: null,
          dose: { sets: { min: 3, max: 3 }, reps: { min: 8, max: 15 }, seconds: null, per_side: false, rest_s: 90, days_per_week: sup.days_per_week },
          rir_target: 3,
          cues: [],
          basis: "prescription",
          updated_at: "2026-11-01T09:00:00Z",
        },
        exercise_name: sup.exercise_id === "hanging-knee-raise" ? "Elevación de rodillas colgado" : sup.exercise_id,
        available: true,
        basis_text: "Días por semana: pauta orientativa, sin referencia verificada.",
        bases: [{ field: "reps", text: "Heurística de práctica profesional, sin referencia verificada", verified: false }],
      })),
      has_catalog_plan: true,
      can_train: def.plan.support.length > 0,
    };
  });
}

export function lsitSummary(reached = 3, overrides: Partial<GoalSummary> = {}): GoalSummary {
  const stages = lsitStages(reached);
  const level = stages[reached - 1];
  const next = stages[reached];
  return {
    goal: {
      id: 1,
      kind: "skill",
      title: "L-sit",
      category: "calisthenics",
      skill_id: "l-sit",
      target_ref: null,
      free: null,
      start_stages: 1,
      due_date: null,
      priority: "high",
      status: "active",
      completed_at: null,
      created_at: "2026-11-01T09:00:00Z",
    },
    display_unit: null,
    display_step_si: null,
    direction: null,
    target_name: null,
    has_active_target: false,
    start_si: 1,
    current_si: reached,
    target_si: 6,
    due_date: null,
    progress_pct: Math.round((reached / 6) * 100),
    state: reached === 6 ? "reached" : "in-progress",
    skill: {
      reached,
      total: 6,
      level_position: level ? level.position : null,
      level_name: level ? level.name : null,
      next_stage_id: next ? next.id : null,
      next_name: next ? next.name : null,
      progress_pct: Math.round((reached / 6) * 100),
    },
    next_milestone_si: null,
    suggest_complete: reached === 6,
    attempts: 1,
    last_attempt_at: "2026-12-09T18:00:00Z",
    demanding: false,
    remaining: lsitRemaining(reached),
    ...overrides,
  };
}

/** As Rust sends it: the middle part changes in every run. */
export const MEDIA_BASE = "bodyos-media://localhost/0123456789abcdef0123456789abcdef/";

export function lsitDetail(reached = 3, overrides: Partial<GoalSummary> = {}): GoalDetail {
  return {
    summary: lsitSummary(reached, overrides),
    stages: lsitStages(reached),
    milestones: [],
    attempts: [
      {
        id: 7,
        goal_id: 1,
        stage_id: 102,
        performed_at: "2026-12-09T18:00:00Z",
        performed_on: "2026-12-09",
        success: true,
        value_si: null,
        duration_s: 12,
        notes: "codos bloqueados",
        practice: false,
        created_at: "2026-12-09T18:01:00Z",
        media: [
          { id: 31, attempt_id: 7, kind: "video", mime: "video/quicktime", size_bytes: 80 * 1024 * 1024, created_at: "2026-12-09T18:02:00Z", available: true },
          { id: 32, attempt_id: 7, kind: "photo", mime: "image/jpeg", size_bytes: 2048, created_at: "2026-12-09T18:02:00Z", available: false },
        ],
      },
    ],
    events: [
      { id: 1, at: "2026-11-01T09:00:00Z", kind: "created", label: "L-sit", from: null, to: null },
      { id: 2, at: "2026-11-02T10:00:00Z", kind: "stage-reached", label: "Tuck L-sit", from: null, to: null },
      { id: 3, at: "2026-12-09T18:00:00Z", kind: "attempt-recorded", label: "L-sit con una pierna", from: null, to: null },
    ],
    series: [],
    skill_def: lsit,
    media_base: MEDIA_BASE,
    measurement: false,
    stop_text: null,
    phases: lsitPhases(reached),
  };
}

export function sprintSummary(overrides: Partial<GoalSummary> = {}): GoalSummary {
  return {
    goal: {
      id: 2,
      kind: "performance",
      title: "10 m en 1,80 s",
      category: "performance",
      skill_id: null,
      target_ref: { kind: "assessment", ref_id: "sprint-10m", side: "none" },
      free: null,
      start_stages: null,
      due_date: null,
      priority: "low",
      status: "active",
      completed_at: null,
      created_at: "2026-11-01T09:00:00Z",
    },
    display_unit: "s",
    display_step_si: 0.01,
    direction: "lower-better",
    target_name: "Sprint 10 m",
    has_active_target: true,
    start_si: 1.93,
    current_si: 1.86,
    target_si: 1.8,
    due_date: "2027-03-30",
    progress_pct: 54,
    state: "in-progress",
    skill: null,
    next_milestone_si: 1.85,
    suggest_complete: false,
    attempts: 0,
    last_attempt_at: null,
    demanding: false,
    remaining: { current_phase: 2, total_phases: 3, phases_left: 2, left_si: 0.06, estimate: { ...NO_ESTIMATE, status: "not-applicable" } },
    ...overrides,
  };
}

export function sprintDetail(overrides: Partial<GoalSummary> = {}): GoalDetail {
  return {
    summary: sprintSummary(overrides),
    stages: [],
    milestones: [
      { milestone: { id: 1, value_si: 1.9 }, reached_at: "2026-11-15T10:00:00Z" },
      { milestone: { id: 2, value_si: 1.85 }, reached_at: null },
    ],
    attempts: [],
    events: [
      { id: 1, at: "2026-11-01T09:00:00Z", kind: "created", label: "10 m en 1,80 s", from: null, to: null },
      { id: 0, at: "2026-12-01T09:00:00Z", kind: "target-changed", label: null, from: "1.85", to: "1.8" },
    ],
    series: [
      { on: "2026-11-01", at: "2026-11-01T09:00:00Z", value: 1.93, estimated: false },
      { on: "2026-11-15", at: "2026-11-15T10:00:00Z", value: 1.88, estimated: false },
      { on: "2026-12-01", at: "2026-12-01T10:00:00Z", value: 1.86, estimated: false },
    ],
    skill_def: null,
    media_base: MEDIA_BASE,
    measurement: false,
    stop_text: null,
    phases: [
      [{ type: "milestone", milestone_id: 1 }, 1.93, 1.9, "reached", "2026-11-15T10:00:00Z", 0, 100],
      [{ type: "milestone", milestone_id: 2 }, 1.9, 1.85, "current", null, 0.01, 80],
      [{ type: "final" }, 1.85, 1.8, "pending", null, 0.06, 0],
    ].map(([key, from, to, state, at, left, pct], i) => ({
      phase: {
        key: key as GoalPhaseView["phase"]["key"],
        position: i + 1,
        name: "",
        state: state as GoalPhaseView["phase"]["state"],
        reached_at: at as string | null,
        criterion: null,
        from_si: from as number,
        to_si: to as number,
        best: 1.86,
        left: left as number,
        pct: pct as number,
      },
      practice: null,
      support: [],
      has_catalog_plan: false,
      can_train: false,
    })),
  };
}

export function completedSummary(): GoalSummary {
  const s = lsitSummary(6);
  return {
    ...s,
    goal: { ...s.goal, id: 3, title: "Pino (handstand)", skill_id: "handstand", status: "completed", completed_at: "2026-10-20T10:00:00Z" },
    suggest_complete: false,
  };
}
