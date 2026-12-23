import { useEffect, useRef, type ReactNode } from "react";

/** Section folded by default. `openWhen` opens it each time it becomes something new, for
 * example after an error in one of its fields; the user can always fold it again. */
export function Fold(props: { summary: ReactNode; openWhen?: unknown; className?: string; children: ReactNode }) {
  const ref = useRef<HTMLDetailsElement>(null);
  const { openWhen } = props;
  useEffect(() => {
    if (openWhen && ref.current) ref.current.open = true;
  }, [openWhen]);
  return (
    <details ref={ref} className={`fold${props.className ? ` ${props.className}` : ""}`}>
      <summary>{props.summary}</summary>
      {props.children}
    </details>
  );
}
