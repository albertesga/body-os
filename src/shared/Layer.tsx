import { useEffect, useRef, type KeyboardEvent, type ReactNode } from "react";

const FOCUSABLE = 'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), summary, [tabindex]:not([tabindex="-1"])';

/** Neither the page nor the shortcuts of the app hear the key. */
function swallow(e: KeyboardEvent) {
  e.preventDefault();
  e.stopPropagation();
}

/** Covers the app while something runs that nothing should interrupt: there is nothing to press,
 * and the focus goes back afterwards. */
export function Blocking({ label, children }: { label: string; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    root.current?.focus({ preventScroll: true });
    return () => before?.focus?.({ preventScroll: true });
  }, []);
  return (
    <div ref={root} className="layer blocking" role="alertdialog" aria-modal="true" aria-label={label} tabIndex={-1} onKeyDown={swallow}>
      {children}
    </div>
  );
}

/** Full-screen layer over the app: Escape or × closes it, Tab stays inside and the focus
 * goes back to where it was. */
export function Layer(props: { label: string; closeLabel?: string; onClose: () => void; className?: string; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  const close = useRef(props.onClose);
  useEffect(() => {
    close.current = props.onClose;
  });
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    // The field a form starts with, if it has one.
    (root.current?.querySelector<HTMLElement>("[data-autofocus]") ?? root.current)?.focus({ preventScroll: true });
    return () => before?.focus?.({ preventScroll: true });
  }, []);
  // A button that goes away takes the focus with it: bring it back to the top layer, so
  // Escape and Tab keep working.
  useEffect(() => {
    if (document.activeElement === document.body && !root.current?.querySelector(".layer")) root.current?.focus({ preventScroll: true });
  });
  return (
    <div
      ref={root}
      className={`layer${props.className ? ` ${props.className}` : ""}`}
      role="dialog"
      aria-modal="true"
      aria-label={props.label}
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.stopPropagation();
          close.current();
          return;
        }
        if (e.key !== "Tab") return;
        const items = [...(root.current?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [])];
        const first = items[0];
        const last = items.at(-1);
        if (!first || !last) return;
        if (e.shiftKey && (document.activeElement === first || document.activeElement === root.current)) {
          e.preventDefault();
          last.focus();
        } else if (!e.shiftKey && document.activeElement === last) {
          e.preventDefault();
          first.focus();
        }
      }}
    >
      <button type="button" className="layer-close" aria-label={props.closeLabel ?? "Cerrar"} onClick={props.onClose}>
        ×
      </button>
      {props.children}
    </div>
  );
}
