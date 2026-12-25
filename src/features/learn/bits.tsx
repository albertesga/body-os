// Small pieces every tool of Aprender repeats: a choice among a few, an error, and an action
// that saves something.
import { useCallback, useState } from "react";
import { errorMessage } from "../../ipc/api";

export const Problem = ({ text }: { text?: string }) =>
  text ? (
    <p className="banner banner-error" role="alert">
      {text}
    </p>
  ) : null;

/** Runs one action at a time and keeps why it failed. It answers whether it went well. */
export function useAct() {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const act = useCallback(async <T,>(op: () => Promise<T>, done?: (result: T) => void): Promise<boolean> => {
    setBusy(true);
    setError(undefined);
    try {
      const result = await op();
      setBusy(false);
      done?.(result);
      return true;
    } catch (e) {
      setError(errorMessage(e));
      setBusy(false);
      return false;
    }
  }, []);
  return { busy, error, act, setError };
}

export function Picks<T extends string | number>(props: { label: string; value: T | null; options: { id: T; label: string }[]; onChange: (id: T) => void }) {
  return (
    <div className="picks-row" role="group" aria-label={props.label}>
      {props.options.map((o) => (
        <button key={o.id} type="button" aria-pressed={props.value === o.id} onClick={() => props.onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}
