import { useEffect, useState } from "react";
import { todayIso } from "./dates";

/** Local date, which changes by itself if the app stays open past midnight. */
export function useToday(fixed?: string): string {
  const [today, setToday] = useState(() => todayIso());
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout>;
    // Right at midnight, and every 30 s in case the computer was asleep then.
    const wait = () => {
      const now = new Date();
      const midnight = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
      timer = setTimeout(
        () => {
          setToday(todayIso());
          wait();
        },
        Math.min(30_000, midnight.getTime() - now.getTime()),
      );
    };
    wait();
    return () => clearTimeout(timer);
  }, []);
  return fixed ?? today;
}
