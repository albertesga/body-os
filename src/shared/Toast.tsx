import { useEffect, useRef } from "react";

const SHOWN_MS = 6000;

/** Short note over any screen that goes away by itself. */
export function Toast(props: { text: string; action?: { label: string; onClick: () => void }; /** It waits to be closed: what it offers is nowhere else. */ stay?: boolean; onEnd: () => void }) {
  const end = useRef(props.onEnd);
  useEffect(() => {
    end.current = props.onEnd;
  });
  const { stay } = props;
  useEffect(() => {
    if (stay) return;
    const t = setTimeout(() => end.current(), SHOWN_MS);
    return () => clearTimeout(t);
  }, [props.text, stay]);
  return (
    <div className="toast" role="status">
      <p>
        {props.text}
        {props.action && (
          <button type="button" onClick={props.action.onClick}>
            {props.action.label}
          </button>
        )}
        {stay && (
          <button type="button" onClick={props.onEnd}>
            Cerrar
          </button>
        )}
      </p>
    </div>
  );
}
