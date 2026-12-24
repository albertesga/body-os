import { useCallback } from "react";
import type { MethodView } from "../../../ipc/bindings/learn/MethodView";
import { tools } from "../../../ipc/learnTools";
import { useLoad } from "../../../shared/useLoad";
import { longDate } from "../labels";

/** To tell again the same thing: which of the previous times this one repeats. */
export function RepeatOf(props: { domainId: string; method: MethodView; value: number | null; onChange: (id: number | null) => void }) {
  const { domainId, method } = props;
  const load = useLoad(useCallback(() => tools.getPortfolio(domainId), [domainId]));
  const before = (load.data ?? []).filter((e) => e.kind === "production").filter((e) => e.methodLabel === method.label);
  if (before.length === 0) return null;
  return (
    <div className="mini-form">
      <label>
        Repetir una de las anteriores
        <select value={props.value ?? ""} onChange={(e) => props.onChange(e.target.value ? Number(e.target.value) : null)}>
          <option value="">No, es nueva</option>
          {before.slice(0, 10).map((e) => (
            <option key={e.attemptId} value={e.attemptId}>
              {longDate(e.occurredAt)}
              {e.prompt && `: ${e.prompt.slice(0, 60)}`}
            </option>
          ))}
        </select>
      </label>
    </div>
  );
}
