// Look and keyboard of one step of a session: what it is about, big and on the colour of the
// domain; the question and its answer, beside it.
import { createContext, useContext, useEffect, useRef, type ReactNode } from "react";

/** Shown once a step is answered; it takes the place of the buttons of the step. */
export const VerdictContext = createContext<ReactNode>(null);

/** Big text of the stage: smaller as it gets longer. */
export function Big(props: { children: string; lang?: string }) {
  const n = props.children.length;
  return (
    <p className="big" data-size={n > 140 ? "s" : n > 60 ? "m" : n > 24 ? "l" : undefined} lang={props.lang}>
      {props.children}
    </p>
  );
}

export function Frame(props: { title: string; stage?: ReactNode; children?: ReactNode; footer: ReactNode }) {
  const verdict = useContext(VerdictContext);
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    // Fields with autofocus keep it. The title takes it otherwise, so a screen reader reads each new step.
    if (!/^(INPUT|TEXTAREA)$/.test(document.activeElement?.tagName ?? "")) heading.current?.focus();
  }, [props.title]);
  const body = (
    <div className={props.stage ? "split-info" : "ses-board"}>
      <h1 ref={heading} tabIndex={-1} className="ask">
        {props.title}
      </h1>
      {props.children}
      {verdict ?? <div className="ses-actions">{props.footer}</div>}
    </div>
  );
  if (!props.stage) return body;
  return (
    <div className="split">
      <div className="stage word-stage">{props.stage}</div>
      {body}
    </div>
  );
}

const editing = (t: EventTarget | null) => t instanceof HTMLElement && /^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName);

/** Keyboard of a step: numbers choose, Enter confirms. Enter on a button that is not an option
 * keeps its own meaning, and in a long text it writes a new line. */
export function useStepKeys({ onNumber, onEnter }: { onNumber?: (n: number) => void; onEnter?: () => void }) {
  const last = useRef({ onNumber, onEnter });
  useEffect(() => {
    last.current = { onNumber, onEnter };
  });
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || e.repeat) return;
      const { onNumber, onEnter } = last.current;
      const n = Number(e.key);
      if (onNumber && n >= 1 && n <= 9 && !editing(e.target)) {
        e.preventDefault();
        onNumber(n);
        // The focus follows the choice, so that Enter confirms it even after listening again.
        document.querySelectorAll<HTMLElement>(".ses [data-option]")[n - 1]?.focus();
      } else if (e.key === "Enter" && onEnter && !(e.target instanceof HTMLTextAreaElement)) {
        const button = e.target instanceof HTMLElement ? e.target.closest("button") : null;
        if (button && !button.hasAttribute("data-option")) return;
        e.preventDefault();
        onEnter();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}

export type OptionState = "idle" | "selected" | "right" | "wrong";

/** Big answer button. Right and wrong add a word, so colour is never alone. */
export function OptionButton(props: { state: OptionState; number?: number; disabled?: boolean; lang?: string; onClick: () => void; children: ReactNode }) {
  const { state } = props;
  return (
    <button type="button" data-option data-r={state === "idle" ? undefined : state} aria-pressed={state === "selected"} disabled={props.disabled} onClick={props.onClick}>
      {props.number !== undefined && <kbd aria-hidden="true">{props.number}</kbd>}
      <span lang={props.lang}>{props.children}</span>
      {state === "right" && <em>✓ Correcta</em>}
      {state === "wrong" && <em>Tu respuesta</em>}
    </button>
  );
}
