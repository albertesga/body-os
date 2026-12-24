import { useEffect, useState } from "react";
import { todayIso } from "./dates";

/** Local date, which changes by itself if the app stays open past midnight. */
export function useToday(fixed?: string): string {
  const [today, setToday] = useState(() => todayIso());
  useEffect(() => {
    const t = setInterval(() => setToday(todayIso()), 30_000);
    return () => clearInterval(t);
  }, []);
  return fixed ?? today;
}
