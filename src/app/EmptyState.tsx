import type { ReactNode } from "react";

/** Empty screen or section: what is missing and, when there is one, the next step (it only navigates or opens a form). */
export function EmptyState(props: { title?: string; children: ReactNode; action?: { label: string; onClick: () => void } }) {
  return (
    <section className="empty-state">
      {props.title && <h2>{props.title}</h2>}
      <p className="muted">{props.children}</p>
      {props.action && (
        <button type="button" className="btn btn-primary" onClick={props.action.onClick}>
          {props.action.label}
        </button>
      )}
    </section>
  );
}
