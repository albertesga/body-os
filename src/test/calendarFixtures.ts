// In-memory calendar of the Mac: one account with a calendar for the app and two to look at.
import type { CalendarSyncInput } from "../ipc/bindings/CalendarSyncInput";
import type { CalendarSyncState } from "../ipc/bindings/CalendarSyncState";
import type { ExternalEvent } from "../ipc/bindings/ExternalEvent";
import type { IntegrationInfo } from "../ipc/bindings/IntegrationInfo";
import type { SyncReport } from "../ipc/bindings/SyncReport";

export const CALENDAR_SOURCE: IntegrationInfo = {
  id: "mac_calendar",
  name: "Calendario del Mac",
  source: "Google Calendar, iCloud y las demás cuentas de la app Calendario",
  data_types: ["Eventos de los calendarios que elijas"],
  status: "available",
  status_reason: null,
  method: "system",
  last_import: null,
  last_error: null,
  sync: "off",
  permissions: ["Calendario de macOS, solo si lo conectas"],
  config: [],
};

export const QUIET: SyncReport = { changed: false, notices: [], paused: null, access_lost: false, error: null };

export const externalEvent = (e: Partial<ExternalEvent> & { date: string }): ExternalEvent => ({
  key: `event@${e.date}-${e.start_min ?? 0}`,
  title: "Comité",
  calendar: "Trabajo",
  start_min: e.all_day ? 0 : 600,
  duration_min: e.all_day ? 0 : 60,
  all_day: false,
  busy: true,
  ...e,
});

export const CONNECTED: Partial<CalendarSyncState> = { access: "granted", connected: true };

export function mockCalendarState(init: Partial<CalendarSyncState> = {}) {
  const calendars = [
    { id: "own", title: "Plan OS", account: "Google", writable: true },
    { id: "work", title: "Trabajo", account: "Google", writable: true },
    { id: "days", title: "Festivos", account: "", writable: false },
  ];
  const state = {
    calendar: {
      access: "not_asked",
      connected: false,
      calendars: init.connected ? calendars : [],
      read_ids: [],
      target_id: null,
      publish_study: true,
      publish_meals: false,
      paused: null,
      last_sync_at: null,
      last_error: null,
      ...init,
    } as CalendarSyncState,
    /** Answers of the next syncs. */
    reports: [] as SyncReport[],
  };
  const set = (s: Partial<CalendarSyncState>) => (state.calendar = { ...state.calendar, ...s });
  const next = () => state.reports.shift() ?? { ...QUIET, paused: state.calendar.paused };
  const handlers: Record<string, (a: Record<string, unknown>) => unknown> = {
    get_calendar_sync: () => state.calendar,
    connect_calendar: () => set({ access: "granted", connected: true, calendars }),
    save_calendar_sync: (a) => set({ ...(a.settings as CalendarSyncInput), paused: null }),
    sync_calendar: () => {
      if (state.calendar.connected && state.calendar.access !== "granted") return { ...QUIET, access_lost: true, error: "macOS no deja leer el calendario. Conéctalo otra vez." };
      if (state.calendar.connected && !state.calendar.paused) set({ last_sync_at: "2026-12-10T12:20:00Z" });
      return next();
    },
    resolve_calendar_pause: () => {
      set({ paused: null });
      return next();
    },
    disconnect_calendar: () => set({ connected: false, paused: null }),
  };
  return { state, handlers };
}
