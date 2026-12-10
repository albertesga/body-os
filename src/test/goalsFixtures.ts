// Test data for the goals screen (mockIPC). Fake values, not from a person or a study.
import skillsJson from "../../data/goals/skills.json";
import type { GoalCatalog } from "../ipc/bindings/GoalCatalog";
import type { GoalDetail } from "../ipc/bindings/GoalDetail";
import type { GoalStage } from "../ipc/bindings/GoalStage";
import type { GoalSummary } from "../ipc/bindings/GoalSummary";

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
    ...overrides,
  };
}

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
    stop_text: null,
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
    stop_text: null,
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
