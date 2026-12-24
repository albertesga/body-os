import type { ReactNode } from "react";
import type { Exercise } from "../ipc/bindings/Exercise";
import { ExerciseMotion } from "../shared/ExerciseMotion";

/** Empty screen or section: what is missing and, when there is one, the next step (it only
 * navigates or opens a form). `exercise` moves next to the text, as decoration. */
export function EmptyState(props: { title?: string; children: ReactNode; action?: { label: string; onClick: () => void }; exercise?: Exercise }) {
  return (
    <section className="empty-state" data-look={props.exercise ? "" : undefined}>
      <div>
        {props.title && <h2>{props.title}</h2>}
        <p>{props.children}</p>
        {props.action && (
          <button type="button" className="btn btn-primary btn-xl" onClick={props.action.onClick}>
            {props.action.label}
          </button>
        )}
      </div>
      {props.exercise && <ExerciseMotion exercise={props.exercise} />}
    </section>
  );
}
