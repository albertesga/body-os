import { useCallback, useRef } from "react";

/** Only the last request counts: `ask()` returns a check that says whether its answer is still
 * the one wanted, for a screen that asks again before the previous answer arrives. */
export function useLatest(): () => () => boolean {
  const last = useRef(0);
  return useCallback(() => {
    const mine = ++last.current;
    return () => mine === last.current;
  }, []);
}
