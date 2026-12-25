// A few things worth doing now, each one with the data it comes from. They can wait or go away.
import type { Recommendation } from "../../../ipc/bindings/learn/Recommendation";
import type { Recommendations } from "../../../ipc/bindings/learn/Recommendations";
import { tools } from "../../../ipc/learnTools";
import { addDays, todayIso } from "../../../shared/dates";
import { Problem, useAct } from "../../../shared/bits";
import type { LearnLayer } from "../LearnLayers";

/** Where each rule sends the user. */
function placeOf(r: Recommendation): LearnLayer | null {
  const id = r.action.targetId;
  switch (r.ruleKey) {
    case "overdue_review":
      return { kind: "study", target: { kind: "review" } };
    case "receptive_only_vocabulary":
      return { kind: "methods", domainId: "english" };
    case "timeline_reconstruction":
      return { kind: "methods", domainId: "history" };
    case "skill_stale":
      return { kind: "plans" };
    case "connect_concepts":
      return id === null ? null : { kind: "card", id };
    case "revisit_source":
      return id === null ? null : { kind: "source", id };
    case "goal_pace":
      return id === null ? null : { kind: "goal", id };
    default:
      return null;
  }
}

export function Suggestions({ data, onChanged, onOpen }: { data: Recommendations; onChanged: (r: Recommendations) => void; onOpen: (l: LearnLayer) => void }) {
  const { busy, error, act } = useAct();
  const putOff = (r: Recommendation, untilOn: string | null) =>
    void act(() => tools.putOffSuggestion({ ruleKey: r.ruleKey, subjectKind: r.subjectKind, subjectId: r.subjectId, fingerprint: r.fingerprint, untilOn }), onChanged);
  if (data.items.length === 0) return null;
  return (
    <section aria-labelledby="learn-suggestions">
      <h2 id="learn-suggestions">Para seguir</h2>
      <Problem text={error} />
      <ul className="rows">
        {data.items.map((r) => {
          const place = placeOf(r);
          return (
            <li key={`${r.ruleKey}-${r.subjectId}`} className="row-line">
              <span>
                <b>{r.title}</b> {r.why.map((w) => w.text).join(" ")}
              </span>
              <div className="row">
                {place && (
                  <button type="button" className="btn" onClick={() => onOpen(place)}>
                    {r.action.label}
                  </button>
                )}
                <button type="button" className="btn-text" disabled={busy} aria-label={`Dejar para dentro de una semana: ${r.title}`} onClick={() => putOff(r, addDays(todayIso(), 7))}>
                  En una semana
                </button>
                <button type="button" className="btn-text" disabled={busy} aria-label={`Descartar: ${r.title}`} onClick={() => putOff(r, null)}>
                  Descartar
                </button>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
