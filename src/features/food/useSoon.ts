import { useEffect, useState } from "react";

/** The value once it has stopped changing, so typing does not ask on every key. */
export function useSoon<T>(value: T, ms = 200): T {
  const [soon, setSoon] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setSoon(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return soon;
}
