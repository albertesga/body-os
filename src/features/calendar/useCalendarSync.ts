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
  const [accessLost, setAccessLost] = useState(false);
  const changed = useRef(onChanged);
  useEffect(() => {
    changed.current = onChanged;
  });
  const take = useCallback((r: SyncReport) => {
    setPaused(r.paused);
    setAccessLost(r.access_lost);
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
  /** Asks macOS again. False: it did not give the access, and the settings explain what to do. */
  const giveAccess = useCallback(async () => {
    try {
      if ((await api.connectCalendar()).access !== "granted") return false;
      take(await api.syncCalendar(today, true));
      // The events that were missing are read again even if nothing was written.
      changed.current();
      return true;
    } catch {
      return false;
    }
  }, [today, take]);
  return { notice: notices[0], paused, accessLost, giveAccess, take, shown, dismiss };
}
