import { cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "../../app/App";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";

function setup(today: string, hour: number, o: { islands?: Parameters<typeof mockWeekState>[1]; broken?: boolean; mealsFailed?: boolean } = {}) {
  vi.setSystemTime(new Date(`${today}T${String(hour).padStart(2, "0")}:00:00`));
  const plan = mockPlanState({ withPlan: false, today });
  const week = mockWeekState(plan, o.islands);
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers, ...(o.mealsFailed ? { get_week: (a) => ({ ...(week.handlers.get_week!(a) as object), meals_status: "failed" }) } : {}), ...(o.broken ? { get_week: () => { throw { kind: "internal", field: null, message: "No." }; } } : {}) });
  render(<App today={today} />);
  return { user: userEvent.setup(), backend };
}
const notice = () => screen.queryByRole("region", { name: "Preparar la semana" });
beforeEach(() => vi.useFakeTimers({ toFake: ["Date"] }));
afterEach(() => vi.useRealTimers());

describe("Offer to prepare the week", () => {
  it("on Sunday afternoon opens the next week, and ends in it", async () => {
    const { user } = setup("2026-12-13", 17);
    expect(await screen.findByText("Aún no tiene nada con hora.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Preparar la semana" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Prepara tu semana" })).toBeInTheDocument();
    expect(screen.getByText("Semana del 14 al 20 de diciembre")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Salir" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Semana del 14 al 20 de diciembre" })).toBeInTheDocument();
  });

  it("goes away for the rest of the visit when turned down", async () => {
    const { user } = setup("2026-12-14", 9);
    await user.click(await screen.findByRole("button", { name: "Ahora no" }));
    expect(notice()).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Semana" }));
    await user.click(screen.getByRole("button", { name: "Hoy" }));
    await screen.findByRole("heading", { level: 1 });
    expect(notice()).not.toBeInTheDocument();
  });

  it("says nothing on Tuesday, once everything has its hour or if the week cannot be read", async () => {
    const first = setup("2026-12-15", 9);
    await screen.findByRole("heading", { level: 1 });
    expect(first.backend.callsTo("get_week")).toHaveLength(0);
    cleanup();
    const ready = setup("2026-12-14", 9, { islands: [{ date: "2026-12-16", start_min: 600 }] });
    await waitFor(() => expect(ready.backend.callsTo("get_week").length).toBeGreaterThan(0));
    await screen.findByRole("heading", { level: 1 });
    expect(notice()).not.toBeInTheDocument();
    cleanup();
    const broken = setup("2026-12-14", 9, { broken: true });
    await waitFor(() => expect(broken.backend.callsTo("get_week").length).toBeGreaterThan(0));
    await screen.findByRole("heading", { level: 1 });
    expect(notice()).not.toBeInTheDocument();
  });

  it("does not call empty a week whose meals could not be read", async () => {
    const { backend } = setup("2026-12-14", 9, { mealsFailed: true });
    await waitFor(() => expect(backend.callsTo("get_week").length).toBeGreaterThan(0));
    await screen.findByRole("heading", { level: 1 });
    expect(notice()).not.toBeInTheDocument();
  });

  it("from the Semana, prepares the week on screen if it is still to come", async () => {
    const { user } = setup("2026-12-16", 9);
    await user.click(await screen.findByRole("button", { name: "Semana" }));
    await user.click(screen.getByRole("button", { name: "Semana siguiente" }));
    await user.click(screen.getByRole("button", { name: "Preparar la semana" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Prepara tu semana" })).toBeInTheDocument();
    expect(screen.getByText("Semana del 21 al 27 de diciembre")).toBeInTheDocument();
  });
});
