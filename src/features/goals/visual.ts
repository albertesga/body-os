// Picture and zone of a goal or challenge, taken from the exercises it is trained with.
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalRecord } from "../../ipc/bindings/GoalRecord";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { PerformanceTemplate } from "../../ipc/bindings/PerformanceTemplate";
import type { SkillDef } from "../../ipc/bindings/SkillDef";
import { artUrls } from "../../shared/ExerciseArt";
import { zoneOf, type Zone } from "../../shared/zones";

type ById = ReadonlyMap<string, Exercise>;
export type Visual = { exercise?: Exercise; zone: Zone };

/** First illustrated exercise of the list, else the first known one. */
function pick(ids: string[], byId: ById): Visual {
  const known = ids.flatMap((id) => byId.get(id) ?? []);
  const exercise = known.find((e) => artUrls(e).length > 0) ?? known[0];
  return { exercise, zone: exercise ? zoneOf(exercise) : "core" };
}

/** A challenge looks like the exercise with its name, or like what trains its last phases. */
export function skillVisual(s: SkillDef, byId: ById): Visual {
  const support = [...s.stages].reverse().flatMap((st) => st.plan.support.map((x) => x.exercise_id));
  return pick([s.id, ...support], byId);
}

export function templateVisual(t: PerformanceTemplate, byId: ById): Visual {
  return pick([...t.options.filter((o) => o.target_kind === "exercise-e1rm").map((o) => o.ref_id), ...t.support.map((x) => x.exercise_id)], byId);
}

export function goalVisual(g: GoalRecord, catalog: GoalCatalog | undefined, byId: ById): Visual {
  const skill = catalog?.skills.find((s) => s.id === g.skill_id);
  if (skill) return skillVisual(skill, byId);
  const ref = g.target_ref?.ref_id;
  const template = catalog?.performance_templates?.find((t) => t.options.some((o) => o.ref_id === ref));
  if (template) return templateVisual(template, byId);
  return pick(ref ? [ref] : [], byId);
}

const PRIORITY = { high: 0, medium: 1, low: 2 } as const;

/** Active goal with the highest priority; on ties, the oldest one. */
export function mainGoal(goals: GoalSummary[]): GoalSummary | undefined {
  return goals.filter((g) => g.goal.status === "active").sort((a, b) => PRIORITY[a.goal.priority] - PRIORITY[b.goal.priority] || a.goal.id - b.goal.id)[0];
}
