import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { CalendarSyncState } from "../../ipc/bindings/CalendarSyncState";
import { CONNECTED, mockCalendarState } from "../../test/calendarFixtures";
import { mockBackend } from "../../test/fixtures";
import { CalendarPanel } from "./CalendarPanel";

type Handlers = Parameters<typeof mockBackend>[1];
async function setup(init: Partial<CalendarSyncState> = {}, handlers: Handlers = {}) {
  const calendar = mockCalendarState(init);
  const backend = mockBackend({}, { ...calendar.handlers, ...handlers });
  const onReport = vi.fn();
  render(
    <CalendarPanel today="2026-12-10" onReport={onReport} />,
  );
  await waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
  return { user: userEvent.setup(), backend, calendar, onReport };
}
const press = (name: string) => screen.getByRole("button", { name });

describe("Calendar of the Mac", () => {
  it("connects, chooses calendars and syncs, without writing anywhere before", async () => {
    const { user, backend } = await setup();
    await user.click(press("Conectar"));
    const target = await screen.findByLabelText("Calendario donde escribe Plan OS");
    // The one made for the app comes chosen, and is not one of those it shows.
    expect(target).toHaveValue("own");
    expect(screen.queryByRole("checkbox", { name: "Plan OS (Google)" })).not.toBeInTheDocument();
    // Only the ones that can be written in.
    expect(within(target).getAllByRole("option").map((o) => o.textContent)).toEqual(["Ninguno", "Plan OS (Google)", "Trabajo (Google)"]);
    expect(backend.callsTo("save_calendar_sync")).toHaveLength(0);
    await user.click(screen.getByRole("checkbox", { name: "Trabajo (Google)" }));
    await user.click(screen.getByRole("checkbox", { name: "Comidas" }));
    await user.click(press("Guardar y sincronizar"));
    expect(await screen.findByText(/^Última sincronización: 10 dic/)).toBeInTheDocument();
    expect(backend.callsTo("save_calendar_sync")[0]!.args.settings).toEqual({ read_ids: ["work"], target_id: "own", publish_study: true, publish_meals: true });
    expect(backend.callsTo("sync_calendar")[0]!.args).toEqual({ today: "2026-12-10", force: true });
  });

  it("explains how to give the permission that was denied", async () => {
    const { user } = await setup({ access: "denied" }, { connect_calendar: () => ({ ...mockCalendarState({ access: "denied" }).state.calendar }) });
    expect(screen.getByText(/Privacidad y seguridad, Calendarios/)).toBeInTheDocument();
    await user.click(press("Volver a comprobar"));
    expect(screen.getByText(/Privacidad y seguridad, Calendarios/)).toBeInTheDocument();
  });

  it("says how to create the calendar when there is none for the app", async () => {
    await setup({ ...CONNECTED, calendars: [{ id: "work", title: "Trabajo", account: "Google", writable: true }] });
    expect(screen.getByText(/Créalo en la web de Google Calendar/)).toBeInTheDocument();
  });

  it("keeps the choice of only reading", async () => {
    await setup({ ...CONNECTED, read_ids: ["work"] });
    expect(screen.getByLabelText("Calendario donde escribe Plan OS")).toHaveValue("");
  });

  it("says why it cannot be connected outside a Mac", async () => {
    await setup({ access: "unsupported" });
    expect(screen.getByText("Solo funciona en un Mac con macOS 14 o posterior.")).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("asks what to do when many events vanish", async () => {
    const { user, backend } = await setup({ ...CONNECTED, target_id: "own", paused: "events_missing" });
    expect(screen.getByText("En pausa")).toBeInTheDocument();
    await user.click(press("Volver a publicarlos"));
    expect(await screen.findByText("Conectado")).toBeInTheDocument();
    expect(backend.callsTo("resolve_calendar_pause")[0]!.args).toEqual({ answer: "publish_again", today: "2026-12-10" });
  });

  it("disconnects only after asking about its events", async () => {
    const { user, backend, onReport } = await setup({ ...CONNECTED, target_id: "own" });
    await user.click(press("Desconectar"));
    expect(backend.callsTo("disconnect_calendar")).toHaveLength(0);
    await user.click(press("Dejarlos"));
    expect(await screen.findByRole("button", { name: "Conectar" })).toBeInTheDocument();
    expect(backend.callsTo("disconnect_calendar")[0]!.args).toEqual({ removeEvents: false });
    expect(onReport).toHaveBeenCalledWith(expect.objectContaining({ changed: true }));
  });

  it("shows the error of a save and keeps what was chosen", async () => {
    const { user } = await setup(CONNECTED, {
      save_calendar_sync: () => {
        throw { kind: "validation", field: "target_id", message: "Ese calendario no está o no admite cambios." };
      },
    });
    await user.selectOptions(screen.getByLabelText("Calendario donde escribe Plan OS"), "own");
    await user.click(press("Guardar y sincronizar"));
    expect(await screen.findByRole("alert")).toHaveTextContent("no admite cambios");
    expect(screen.getByLabelText("Calendario donde escribe Plan OS")).toHaveValue("own");
  });
});
