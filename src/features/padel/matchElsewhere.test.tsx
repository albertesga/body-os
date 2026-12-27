// The match from the rest of the app: Plan, the week and Hoy open the same form.
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { describe, expect, it, vi } from "vitest";
import { EXERCISES, mockBackend, PROFILE } from "../../test/fixtures";
import { GOAL_CATALOG } from "../../test/goalsFixtures";
import { mockPadelState } from "../../test/padelFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { ALL_RECS, view } from "../../test/recommendations";
import { mockWeekState } from "../../test/weekFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { CalendarScreen } from "../calendar/CalendarScreen";
import { TodayScreen } from "../today/TodayScreen";
import { WeekScreen } from "../week/WeekScreen";

/** A Tuesday without strength. */
const TODAY = "2026-12-08";
const BY_ID = new Map(EXERCISES.exercises.map((e) => [e.id, e]));

function setup(ui: ReactElement, prepare: (p: ReturnType<typeof mockPadelState>) => void) {
  const plan = mockPlanState({ withPlan: true, today: TODAY });
  const week = mockWeekState(plan);
  const padel = mockPadelState(plan, week, TODAY);
  prepare(padel);
  mockBackend({ profile: PROFILE }, {
    ...mockWorkoutState({}).handlers, ...plan.handlers, ...week.handlers, ...padel.handlers,
    list_goals: () => [], get_goal_catalog: () => GOAL_CATALOG, get_recommendations: () => view(ALL_RECS),
  });
  render(ui);
  return { user: userEvent.setup(), plan, week, padel };
}
const seed = (p: ReturnType<typeof mockPadelState>, date: string, more: object = {}) =>
  p.handlers.save_padel_match!({ today: TODAY, input: { calendar_entry_id: null, date, start_min: null, duration_min: 90, opponents: null, description: null, result: null, ...more } });
const form = () => screen.findByRole("form", { name: "Datos del partido" });

describe("a match from the rest of the app", () => {
  it("opens from Plan the padel that was there before matches", async () => {
    const { user, padel } = setup(<CalendarScreen today={TODAY} byId={BY_ID} />, (p) => p.addPadel(TODAY));
    const card = within(await screen.findByRole("listitem", { name: "Pádel, pendiente" }));
    await user.click(card.getByText("Opciones"));
    await user.click(card.getByRole("button", { name: "Datos del partido del martes 8" }));
    await form();
    // Not a match yet: there is nothing of its own to delete.
    expect(screen.queryByRole("button", { name: "Borrar" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Ganado" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("listitem", { name: "Pádel, completada" })).toBeInTheDocument();
    expect(padel.saved.size).toBe(1);
  });

  it("only offers it on padel", async () => {
    setup(<CalendarScreen today={TODAY} byId={BY_ID} />, (p) => p.addPadel(TODAY, "Natación"));
    await screen.findByRole("listitem", { name: "Natación, pendiente" });
    expect(screen.queryByRole("button", { name: /Datos del partido/ })).toBeNull();
  });

  it("opens from its island in the week, and what changes shows there", async () => {
    const { user } = setup(<WeekScreen today={TODAY} now={() => new Date(2026, 11, 8, 10, 20)} onStarted={vi.fn()} onCook={vi.fn()} onStudy={vi.fn()} />, (p) => seed(p, "2026-12-09", { start_min: 1140 }));
    await user.click(await screen.findByRole("button", { name: /Pádel.*19:00/ }));
    await user.click(screen.getByRole("button", { name: "Datos del partido" }));
    const match = within(await form());
    fireEvent.change(match.getByLabelText("Hora (opcional)"), { target: { value: "20:00" } });
    await user.click(match.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("button", { name: /Pádel.*20:00/ })).toBeInTheDocument();
  });

  const on = { onStarted: vi.fn(), onContinue: vi.fn(), onOpenPlan: vi.fn(), onOpenGoals: vi.fn(), onOpenProgress: vi.fn(), onOpenAdvice: vi.fn(), onCook: vi.fn(), onStudy: vi.fn(), onOpenNutrition: vi.fn(), onSetUpFood: vi.fn(), onSetUpLearn: vi.fn(), onOpenCredits: vi.fn() };

  it("says in Hoy who it is against and takes the result", async () => {
    const { user } = setup(<TodayScreen today={TODAY} active={null} {...on} />, (p) => seed(p, TODAY, { opponents: "Ana y Luis", start_min: 1140 }));
    expect(await screen.findByText(/^Contra Ana y Luis, a las 19:00\. La próxima es/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Hoy, Pádel");
    await user.click(screen.getByRole("button", { name: "Apuntar resultado" }));
    await form();
    fireEvent.change(screen.getByLabelText("Set 1, vosotros"), { target: { value: "4" } });
    fireEvent.change(screen.getByLabelText("Set 1, rivales"), { target: { value: "6" } });
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByText(/Perdido, 4-6\./)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("button", { name: "Ver el partido" })).toBeInTheDocument());
  });
});
