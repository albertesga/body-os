import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { PlanScreen } from "./PlanScreen";

function setup(withPlan = true, extra: { notes?: string[]; unused?: string[] } = {}) {
  const plan = mockPlanState({ withPlan, today: "2026-12-10", ...extra });
  const backend = mockBackend({ profile: PROFILE }, { ...mockWorkoutState().handlers, ...plan.handlers });
  const onStarted = vi.fn();
  render(<PlanScreen today="2026-12-10" onStarted={onStarted} onOpenWorkout={() => {}} onOpenCredits={() => {}} />);
  return { user: userEvent.setup(), backend, plan, onStarted };
}

describe("PlanScreen", () => {
  it("shows the week and the sessions with their exercises on one screen", async () => {
    setup();
    expect(await screen.findByRole("heading", { level: 1, name: "Tu semana" })).toBeInTheDocument();
    const a = await screen.findByRole("article", { name: "Sesión A" });
    const list = within(a).getByRole("list", { name: "Ejercicios de Sesión A" });
    expect(await within(list).findByRole("button", { name: /^Press de banca con barra/ })).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
  });

  it("shows the health notes, the gaps and what was left out", async () => {
    setup(true, { notes: ["Consulta a un profesional sanitario."], unused: ["dumbbell-lateral-raise"] });
    expect(await screen.findByRole("complementary", { name: "Antes de empezar" })).toHaveTextContent("Consulta a un profesional sanitario.");
    expect(await screen.findByText(/no están en ninguna rutina: Elevaciones? lateral/)).toBeInTheDocument();
    expect(within(screen.getByRole("article", { name: "Sesión A" })).getByText(/Opcional: añade un ejercicio de aislamiento/)).toBeInTheDocument();
  });

  it("starts today's session from the week and any session from its card", async () => {
    const { user, backend, onStarted } = setup();
    const today = await screen.findByRole("region", { name: "jueves 10" });
    await user.click(await within(today).findByRole("button", { name: "Empezar Sesión B del jueves 10" }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledTimes(1));
    expect(backend.callsTo("start_workout")[0]!.args.input).toMatchObject({ type: "calendar_entry" });
  });

  it("starts a session from its card", async () => {
    const { user, backend } = setup();
    await user.click(await screen.findByRole("button", { name: "Empezar Sesión A" }));
    await waitFor(() => expect(backend.callsTo("start_workout")[0]?.args.input).toMatchObject({ type: "routine" }));
  });

  it("refreshes the week after creating the sessions", async () => {
    const { user } = setup(false);
    await user.click(await screen.findByRole("button", { name: "Que las proponga la app" }));
    const preview = await screen.findByRole("region", { name: "Vista previa del plan" });
    await user.click(within(preview).getByRole("button", { name: "Guardar plan" }));
    const today = await screen.findByRole("region", { name: "jueves 10" });
    expect(await within(today).findByText("Sesión B")).toBeInTheDocument();
  });

  it("opens the sheet of an exercise", async () => {
    const { user } = setup();
    const a = await screen.findByRole("article", { name: "Sesión A" });
    await user.click(await within(a).findByRole("button", { name: /^Dominada prona/ }));
    expect(await screen.findByRole("dialog", { name: /Dominada prona/ })).toBeInTheDocument();
  });
});
