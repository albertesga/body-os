// Keeps the week and the calendar of the Mac in step while the app is in sight. Rust decides
// everything; here only when to ask, and what to tell afterwards.
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../../ipc/api";
import type { CalendarPause } from "../../ipc/bindings/CalendarPause";
import type { SyncNotice } from "../../ipc/bindings/SyncNotice";
import type { SyncReport } from "../../ipc/bindings/SyncReport";

/** Without changes on either side, asking costs almost nothing. */
const EVERY_MS = 10_000;

export function useCalendarSync(today: string, enabled: boolean, onChanged: () => void) {
  const [notices, setNotices] = useState<SyncNotice[]>([]);
  /** Notices already gone, so that two alike are told apart. */
  const [shown, setShown] = useState(0);
  const [paused, setPaused] = useState<CalendarPause | null>(null);
  const changed = useRef(onChanged);
  useEffect(() => {
    changed.current = onChanged;
  });
  const take = useCallback((r: SyncReport) => {
    setPaused(r.paused);
    if (r.notices.length > 0) setNotices((all) => [...all, ...r.notices]);
    if (r.changed) changed.current();
  }, []);
  useEffect(() => {
    if (!enabled) return;
    let busy = false;
    const sync = async () => {
      if (busy || document.visibilityState === "hidden") return;
      busy = true;
      try {
        const r = await api.syncCalendar(today, false);
        // Also when the day changed meanwhile: what it tells is not told again.
        take(r);
      } catch {
        // The card of the calendar shows the last failure; the week goes on without it.
      }
      busy = false;
    };
    const now = () => void sync();
    now();
    const timer = setInterval(now, EVERY_MS);
    window.addEventListener("focus", now);
    document.addEventListener("visibilitychange", now);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", now);
      document.removeEventListener("visibilitychange", now);
    };
  }, [today, enabled, take]);
  const dismiss = useCallback(() => {
    setNotices((all) => all.slice(1));
    setShown((n) => n + 1);
  }, []);
  return { notice: notices[0], paused, take, shown, dismiss };
}
