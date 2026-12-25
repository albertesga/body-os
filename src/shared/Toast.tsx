import { useEffect, useRef } from "react";

const SHOWN_MS = 6000;

/** Short note over any screen that goes away by itself. */
export function Toast(props: { text: string; action?: { label: string; onClick: () => void }; onEnd: () => void }) {
  const end = useRef(props.onEnd);
  useEffect(() => {
    end.current = props.onEnd;
  });
  useEffect(() => {
    const t = setTimeout(() => end.current(), SHOWN_MS);
    return () => clearTimeout(t);
  }, [props.text]);
  return (
    <div className="toast" role="status">
      <p>
        {props.text}
        {props.action && (
          <button type="button" onClick={props.action.onClick}>
            {props.action.label}
          </button>
        )}
      </p>
    </div>
  );
}
