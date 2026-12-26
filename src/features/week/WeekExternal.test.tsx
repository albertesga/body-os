import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ExternalEvent } from "../../ipc/bindings/ExternalEvent";
import { externalEvent } from "../../test/calendarFixtures";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { WeekScreen } from "./WeekScreen";

async function setup(events: ExternalEvent[], status: "ready" | "failed" = "ready") {
  const plan = mockPlanState({ today: "2026-12-10" });
  const week = mockWeekState(plan, [{ date: "2026-12-08", start_min: 630 }]);
  week.state.external = events;
  week.state.externalStatus = status;
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers });
  render(<WeekScreen today="2026-12-10" now={() => new Date(2026, 11, 10, 13, 20)} onStarted={vi.fn()} onCook={vi.fn()} onStudy={vi.fn()} />);
  await screen.findByRole("heading", { name: "Tiempo de la semana" });
  return { user: userEvent.setup(), backend };
}
const MEETING = /^Comité, martes 8, de 10:00 a 11:00, del calendario Trabajo, se solapa$/;

describe("Events of other calendars in the week", () => {
  it("shows them at their hour, to look at and not to move", async () => {
    const { user, backend } = await setup([externalEvent({ date: "2026-12-08" })]);
    const block = screen.getByRole("button", { name: MEETING });
    expect(block).toHaveAttribute("data-fixed");
    const before = backend.calls.length;
    fireEvent.keyDown(block, { key: "ArrowDown" });
    fireEvent.keyDown(block, { key: "Delete" });
    expect(backend.calls).toHaveLength(before);
    fireEvent.keyDown(block, { key: "Enter" });
    expect(screen.getByRole("region", { name: "Evento del calendario" })).toHaveTextContent("martes 8, de 10:00 a 11:00Calendario: Trabajo");
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(screen.getByRole("button", { name: MEETING })).toHaveFocus();
  });

  it("shows both parts of one that crosses midnight", async () => {
    await setup([externalEvent({ key: "a", date: "2026-12-11", start_min: 1380 }), externalEvent({ key: "b", date: "2026-12-12", start_min: 0 })]);
    expect(screen.getByRole("button", { name: /^Comité, viernes 11, de 23:00 a / })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Comité, sábado 12, de 0?0:00 a 0?1:00/ })).toBeInTheDocument();
  });

  it("puts over the hours the ones that last all day", async () => {
    const { user } = await setup([externalEvent({ date: "2026-12-10", all_day: true, busy: false, title: "", key: 'odd"key' })]);
    await user.click(screen.getByRole("button", { name: "Sin título, jueves 10, todo el día, del calendario Trabajo" }));
    expect(screen.getByRole("region", { name: "Evento del calendario" })).toHaveTextContent("jueves 10, todo el día");
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(screen.getByRole("button", { name: /^Sin título/ })).toHaveFocus();
  });

  it("says that they could not be read, and the week goes on", async () => {
    await setup([], "failed");
    expect(screen.getByText(/No se han podido leer los eventos de tu calendario/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Inglés, martes 8/ })).toBeInTheDocument();
  });
});
