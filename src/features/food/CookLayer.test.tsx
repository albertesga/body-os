import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, type FoodOptions } from "../../test/foodFixtures";
import { CookLayer, type CookTarget } from "./CookLayer";

const TODAY = "2026-12-10";
let clock = new Date(2026, 11, 10, 14, 5).getTime();

/** Lunch with one and a half servings; its second step takes 25 minutes. */
async function setup(target?: CookTarget, o: FoodOptions = {}) {
  const food = mockFoodState({ meals: [[TODAY, 1, "beef-bolognese"]], ...o });
  const backend = mockBackend({ profile: PROFILE }, food.handlers);
  const meal = food.state.meals[0]!;
  meal.servings = 1.5;
  const on = { onExit: vi.fn(), onEaten: vi.fn(), onOpenCredits: vi.fn() };
  render(<CookLayer target={target ?? { kind: "meal", id: meal.id, name: meal.name, eaten: false }} today={TODAY} now={() => clock} {...on} />);
  await screen.findByRole("button", { name: "Empezar a cocinar" });
  return { user: userEvent.setup(), food, backend, meal, on };
}
afterEach(() => {
  vi.useRealTimers();
  clock = new Date(2026, 11, 10, 14, 5).getTime();
});

describe("CookLayer", () => {
  it("shows the amounts of the planned servings and lets tick what is out", async () => {
    const { user } = await setup();
    expect(screen.getByText("Saca esto, para 1,5 raciones.")).toBeInTheDocument();
    const first = screen.getAllByRole("checkbox")[0]!;
    expect(first.closest("li")).toHaveTextContent(/\d+ g$/);
    await user.click(first);
    expect(first).toBeChecked();
  });

  it("warns before starting when a planned meal does not fit any more", async () => {
    await setup(undefined, { blocked: ["beef-bolognese"] });
    expect(screen.getByRole("note")).toHaveTextContent("No encaja con lo que comes:Contiene pescado");
  });

  it("goes one step at a time, also with the arrows, and records only when asked", async () => {
    const { user, food, backend, on } = await setup();
    await user.click(screen.getByRole("button", { name: "Empezar a cocinar" }));
    expect(screen.getByRole("heading", { level: 1, name: "Paso 1 de 4" })).toHaveFocus();
    await user.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}{ArrowRight}");
    expect(screen.getByRole("heading", { level: 1, name: "Paso 4 de 4" })).toBeInTheDocument();
    await user.keyboard("{ArrowLeft}");
    expect(screen.getByRole("heading", { level: 1, name: "Paso 3 de 4" })).toBeInTheDocument();
    expect(backend.callsTo("log_meal")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Me lo he comido" }));
    await waitFor(() => expect(on.onEaten).toHaveBeenCalled());
    expect(food.state.meals[0]!.status).toBe("completed");
  });

  it("leaves the meal pending with Escape", async () => {
    const { user, food, on } = await setup();
    await user.click(screen.getByRole("button", { name: "Empezar a cocinar" }));
    await user.keyboard("{ArrowRight}{Escape}");
    expect(on.onExit).toHaveBeenCalled();
    expect(food.state.meals[0]!.status).toBe("planned");
  });

  it("times a step with minutes, also while another step is on screen", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Empezar a cocinar" }));
    while (!screen.queryByRole("timer")) await user.keyboard("{ArrowRight}");
    const step = Number(/Paso (\d)/.exec(screen.getByRole("heading", { level: 1 }).textContent!)![1]);
    const minutes = parseInt(screen.getByRole("timer").textContent!);
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await user.click(screen.getByRole("button", { name: "Poner el temporizador" }));
    await user.keyboard("{ArrowRight}");
    clock += 60_000;
    act(() => void vi.advanceTimersByTime(300));
    expect(screen.getByRole("button", { name: `Paso ${step}` }).closest("p")).toHaveTextContent(`Paso ${step}: ${minutes - 1}:00`);
    clock += minutes * 60_000;
    act(() => void vi.advanceTimersByTime(300));
    expect(screen.getByRole("alert")).toHaveTextContent("se acabó el tiempo");
    await user.click(screen.getByRole("button", { name: `Paso ${step}` }));
    expect(screen.getByRole("button", { name: "Reiniciar" })).toBeInTheDocument();
  });

  it("puts a recipe that was not in the week in the closest meal, and only once if recording fails", async () => {
    const { user, food, backend, on } = await setup({ kind: "recipe", id: "salmon-avocado-salad", name: "Ensalada de salmón" });
    const log = food.handlers.log_meal!;
    let failing = true;
    // `mockBackend` looks the handler up on each call.
    food.handlers.log_meal = (a) => {
      if (failing) throw { kind: "internal", field: null, message: "No se ha podido guardar." };
      return log(a);
    };
    await user.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}{ArrowRight}");
    await user.click(screen.getByRole("button", { name: "Me lo he comido" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido guardar.");
    failing = false;
    await user.click(screen.getByRole("button", { name: "Me lo he comido" }));
    await waitFor(() => expect(on.onEaten).toHaveBeenCalled());
    expect(backend.callsTo("plan_recipe")).toHaveLength(1);
    expect(backend.callsTo("plan_recipe")[0]!.args.meal).toMatchObject({ date: TODAY, slot: 1, recipe_id: "salmon-avocado-salad" });
  });

  it("does not offer to record again a meal that is already recorded", async () => {
    const { user, backend, meal, on } = await setup();
    const { unmount } = render(<CookLayer target={{ kind: "meal", id: meal.id, name: meal.name, eaten: true }} today={TODAY} {...on} />);
    await waitFor(() => expect(screen.getAllByRole("button", { name: "Empezar a cocinar" })).toHaveLength(2));
    await user.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}{ArrowRight}");
    await user.click(screen.getByRole("button", { name: "Terminar" }));
    expect(on.onExit).toHaveBeenCalled();
    expect(backend.callsTo("log_meal")).toHaveLength(0);
    unmount();
  });
});
