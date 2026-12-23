import { useCallback, useEffect, useState } from "react";
import { api } from "../../ipc/api";
import type { GoalCatalog } from "../../ipc/bindings/GoalCatalog";
import type { GoalSummary } from "../../ipc/bindings/GoalSummary";
import type { RuleId } from "../../ipc/bindings/RuleId";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import { metricPicture, pictureOf, type ById, type Visual } from "../../shared/pictures";
import { goalVisual } from "../goals/visual";

/** Tests without a drawing of their own, by what the rule looks at. */
const RULE_PICTURE: Partial<Record<RuleId, string>> = {
  "recovery-decline": "bodyweight-squat",
  "side-difference": "single-leg-squat",
  "power-decline": "jump-squat",
};

/** Picture and zone of an advice: its exercise, one that covers its muscles, its test or its
 * goal. Goals are only read when some advice is about one; failing to read them leaves the
 * advice without a picture. */
export function useAdviceLook(items: RuleRecommendation[], byId: ById, today: string): (r: RuleRecommendation) => Visual {
  const [goals, setGoals] = useState<{ list: GoalSummary[]; catalog: GoalCatalog }>();
  const about = items.some((r) => r.subject.kind === "goal");
  useEffect(() => {
    if (!about) return;
    let live = true;
    Promise.all([api.listGoals(today), api.getGoalCatalog()]).then(
      ([list, catalog]) => live && setGoals({ list, catalog }),
      () => {},
    );
    return () => {
      live = false;
    };
  }, [about, today]);
  return useCallback(
    (r) => {
      const e = r.evidence;
      if (e.rule === "volume-deficit") return pictureOf(e.alternatives.map((a) => a.exercise_id), byId);
      if (r.subject.kind === "exercise") return pictureOf([r.subject.ref_id], byId);
      if (r.subject.kind === "goal") {
        const goal = goals?.list.find((g) => String(g.goal.id) === r.subject.ref_id)?.goal;
        return goal ? goalVisual(goal, goals?.catalog, byId) : pictureOf([], byId);
      }
      const metric = e.rule === "power-decline" ? e.series.ref_id : r.subject.ref_id;
      const own = metricPicture(metric, undefined, byId);
      return own.exercise ? own : pictureOf([RULE_PICTURE[r.rule.id] ?? ""], byId);
    },
    [byId, goals],
  );
}
