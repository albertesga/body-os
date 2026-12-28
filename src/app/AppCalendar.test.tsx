import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SyncReport } from "../ipc/bindings/SyncReport";
import { CONNECTED, mockCalendarState, QUIET } from "../test/calendarFixtures";
import { mockBackend, PROFILE } from "../test/fixtures";
import { mockPlanState } from "../test/planFixtures";
import { mockWeekState } from "../test/weekFixtures";
import { App } from "./App";

function setup(reports: SyncReport[], init: Parameters<typeof mockCalendarState>[0] = CONNECTED, handlers: Parameters<typeof mockBackend>[1] = {}) {
  const plan = mockPlanState({ today: "2026-12-10" });
  const week = mockWeekState(plan);
  const calendar = mockCalendarState(init);
  calendar.state.reports = reports;
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers, ...calendar.handlers, ...handlers });
  render(<App today="2026-12-10" />);
  return { user: userEvent.setup(), backend, week, calendar };
}
const island = { id: 7, date: "2026-12-08", start_min: 600, duration_min: 60, theme_id: 3, title: "Inglés", note: "Con Ana", done: false, session: null };
const removed: SyncReport = { ...QUIET, changed: true, notices: [{ kind: "removed", title: "Inglés", reason: null, island }] };
const visible = (v: string) => vi.spyOn(document, "visibilityState", "get").mockReturnValue(v as DocumentVisibilityState);
afterEach(() => vi.restoreAllMocks());

describe("Sync with the calendar", () => {
  it("syncs when it opens and when it comes back into sight, never while hidden", async () => {
    const { backend } = setup([]);
    await waitFor(() => expect(backend.callsTo("sync_calendar")).toHaveLength(1));
    expect(backend.callsTo("sync_calendar")[0]!.args).toEqual({ today: "2026-12-10", force: false });
    visible("hidden");
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(backend.callsTo("sync_calendar")).toHaveLength(1);
    visible("visible");
    act(() => void window.dispatchEvent(new Event("focus")));
    await waitFor(() => expect(backend.callsTo("sync_calendar")).toHaveLength(2));
  });

  it("tells what was deleted in the calendar and puts it back", async () => {
    const { user, week } = setup([removed]);
    expect(await screen.findByText(/«Inglés» quitada: la borraste del calendario/)).toBeInTheDocument();
    // The only copy of the island: it waits.
    expect(screen.getByRole("button", { name: "Cerrar" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Deshacer" }));
    await waitFor(() => expect(week.state.islands).toHaveLength(1));
    expect(week.state.islands[0]).toMatchObject({ title: "Inglés", note: "Con Ana", start_min: 600 });
    expect(screen.queryByText(/la borraste del calendario/)).not.toBeInTheDocument();
  });

  it("says on any screen that it is paused and leads to the answer", async () => {
    const { user } = setup([], { ...CONNECTED, target_id: "own", paused: "events_missing" });
    expect(await screen.findByText(/está en pausa/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ver" }));
    await user.click(await screen.findByRole("button", { name: "Quitarlos de la semana" }));
    await waitFor(() => expect(screen.getByText("Conectado")).toBeInTheDocument());
  });

  it("leads from the week to connect it, and stops offering it then", async () => {
    const { user } = setup([], {});
    await user.click(await screen.findByRole("button", { name: "Semana" }));
    await user.click(await screen.findByRole("button", { name: "Conectar calendario" }));
    expect(screen.getByRole("button", { name: "Calendario" })).toHaveAttribute("aria-current", "page");
    await user.click(await screen.findByRole("button", { name: "Conectar" }));
    await user.click(await screen.findByRole("button", { name: "Guardar y sincronizar" }));
    await user.click(screen.getByRole("button", { name: "Semana" }));
    expect(await screen.findByRole("button", { name: "Nueva isla" })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Conectar calendario" })).not.toBeInTheDocument());
  });

  it("says that the permission is missing and gets it back with one button", async () => {
    const { user, calendar } = setup([], { ...CONNECTED, access: "not_asked", target_id: "own", read_ids: ["work"] });
    expect(await screen.findByText(/le falta el permiso de macOS/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Dar permiso" }));
    await waitFor(() => expect(screen.queryByText(/le falta el permiso de macOS/)).not.toBeInTheDocument());
    // Nothing has to be chosen again.
    expect(calendar.state.calendar).toMatchObject({ access: "granted", read_ids: ["work"], target_id: "own" });
  });

  it("explains in the settings what to do when macOS says no", async () => {
    const { user } = setup([], { ...CONNECTED, access: "denied", target_id: "own" }, { connect_calendar: () => ({ ...mockCalendarState({ ...CONNECTED, access: "denied" }).state.calendar }) });
    await user.click(await screen.findByRole("button", { name: "Dar permiso" }));
    expect(await screen.findByText(/Privacidad y seguridad, Calendarios/)).toBeInTheDocument();
    expect(screen.getByText("Sin permiso")).toBeInTheDocument();
  });
});
