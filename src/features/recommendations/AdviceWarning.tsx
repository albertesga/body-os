import type { RuleId } from "../../ipc/bindings/RuleId";
import { NOT_DIAGNOSIS, NOTHING_CHANGED, WARNINGS } from "./labels";

/** What an advice does not mean, in plain sight wherever one is shown. */
export function AdviceWarning(props: { rule: RuleId }) {
  const warning = WARNINGS[props.rule];
  return (
    <p className="advice-warning small">
      {warning && `${warning} `}
      <strong>{NOT_DIAGNOSIS}</strong> {NOTHING_CHANGED}
    </p>
  );
}
