import type { SkillDue } from "../../../ipc/bindings/learn/SkillDue";
import type { PracticePlans } from "../../../ipc/bindings/learn/PracticePlans";
import type { SkillPlan } from "../../../ipc/bindings/learn/SkillPlan";
import { longDate } from "../labels";
import type { MethodTarget } from "./MethodLayer";

/** The exercise of a skill that is due: its first method, telling the last time again when it is
 * a narrative that is repeated. */
const targetOf = (d: SkillDue): MethodTarget => ({ domainId: d.domainId, methodKey: d.methodKeys[0]!, start: true, repeats: d.targetRepetitions ? d.lastAttemptId : null });

const LAST: Record<string, string> = {
  success: "La última vez te salió",
  partial: "La última vez te salió a medias",
  fail: "La última vez no te salió y por eso vuelve antes",
};

/** Why it is due, in words. */
function whyText(p: SkillPlan | undefined): string {
  if (!p) return "";
  const why = p.lastOutcome && p.lastPracticedAt ? `${LAST[p.lastOutcome] ?? "La última vez"}, el ${longDate(p.lastPracticedAt)}.` : "Aún no la has practicado.";
  return p.goal ? `${why} Es para: ${p.goal}.` : why;
}

/** Skills to practise today and why each one. */
export function DueSkills({ data, onPractise }: { data: PracticePlans; onPractise: (t: MethodTarget) => void }) {
  return (
    <ul className="rows">
      {data.queue.today
        .filter((d) => d.methodKeys.length > 0)
        .map((d) => (
          <li key={`${d.kind}-${d.planId ?? d.promptId}`} className="row-line">
            <span>
              <b>{d.skillLabel ?? d.title}</b> {whyText(data.plans.find((p) => p.id === d.planId))}
            </span>
            <button type="button" className="btn btn-primary" aria-label={`Practicar ${d.skillLabel ?? d.title}`} onClick={() => onPractise(targetOf(d))}>
              Practicar
            </button>
          </li>
        ))}
    </ul>
  );
}
