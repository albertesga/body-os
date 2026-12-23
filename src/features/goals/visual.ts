// Picture and zone of a goal or challenge, taken from the exercise library.
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalRecord } from "../../ipc/bindings/GoalRecord";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PerformanceTemplate } from "../../ipc/bindings/PerformanceTemplate";
import type { SkillDef } from "../../ipc/bindings/SkillDef";
import { pictureOf, type ById, type Visual } from "../../shared/pictures";

export type { Visual };

/** The picture of a challenge is chosen in the catalog. */
export function skillVisual(s: SkillDef, byId: ById): Visual {
  return pictureOf([s.art], byId);
}

export function templateVisual(t: PerformanceTemplate, byId: ById): Visual {
  return pictureOf([...t.options.filter((o) => o.target_kind === "exercise-e1rm").map((o) => o.ref_id), ...t.support.map((x) => x.exercise_id)], byId);
}

export function goalVisual(g: GoalRecord, catalog: GoalCatalog | undefined, byId: ById): Visual {
  const skill = catalog?.skills.find((s) => s.id === g.skill_id);
  if (skill) return skillVisual(skill, byId);
  const ref = g.target_ref?.ref_id;
  const template = catalog?.performance_templates?.find((t) => t.options.some((o) => o.ref_id === ref));
  if (template) return templateVisual(template, byId);
  return pictureOf(ref ? [ref] : [], byId);
}

/** First active goal of the list, which Rust sorts by priority, date and age. */
export function mainGoal(goals: GoalSummary[]): GoalSummary | undefined {
  return goals.find((g) => g.goal.status === "active");
}
