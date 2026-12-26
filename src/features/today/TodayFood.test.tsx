import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { CalendarEntry } from "../../ipc/bindings/CalendarEntry";
import type { FoodLogInput } from "../../ipc/bindings/food/FoodLogInput";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, NEEDS_SETUP, type FoodOptions } from "../../test/foodFixtures";
import { FOOD } from "../../test/foodToolsFixtures";
import { GOAL_CATALOG } from "../../test/goalsFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { view as recs } from "../../test/recommendations";
import { mockWeekState } from "../../test/weekFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { TodayScreen } from "./TodayScreen";

const TODAY = "2026-12-10";
const DAY: FoodOptions["meals"] = [[TODAY, 0, "overnight-oats-kiwi", "completed"], [TODAY, 1, "salmon-teriyaki-plate"], [TODAY, 2, "chickpea-cod-stew"]];

/** Thursday 10 with session B at 18:30. */
function setup(o: FoodOptions & { at?: [number, number]; hour?: number | null; active?: boolean; withPlan?: boolean; prepare?: (p: ReturnType<typeof mockPlanState>) => void; handlers?: Record<string, (a: Record<string, unknown>) => unknown> } = {}) {
  const plan = mockPlanState({ withPlan: o.withPlan ?? true, today: TODAY });
  o.prepare?.(plan);
  const food = mockFoodState({ meals: DAY, ...o });
  const hour = o.hour === undefined ? 1110 : o.hour;
  const entry = plan.state.entries.find((e) => e.date === TODAY);
  const week = mockWeekState(plan, hour === null || !entry ? [] : [{ date: TODAY, start_min: hour, duration_min: 60, theme_id: 1, title: null, calendar_entry_id: entry.id }], food);
  const workout = mockWorkoutState({ active: o.active });
  const backend = mockBackend({ profile: PROFILE }, { ...workout.handlers, ...plan.handlers, ...week.handlers, ...food.handlers, list_goals: () => [], get_goal_catalog: () => GOAL_CATALOG, get_recommendations: () => recs([]), ...o.handlers });
  const on = { onStarted: vi.fn(), onContinue: vi.fn(), onOpenPlan: vi.fn(), onOpenGoals: vi.fn(), onOpenProgress: vi.fn(), onOpenAdvice: vi.fn(), onCook: vi.fn(), onStudy: vi.fn(), onOpenNutrition: vi.fn(), onSetUpFood: vi.fn(), onSetUpLearn: vi.fn(), onOpenCredits: vi.fn() };
  const active = o.active ? (workout.handlers.get_active_workout!({}) as WorkoutView) : null;
  render(<TodayScreen today={TODAY} active={active} now={() => new Date(2026, 11, 10, ...(o.at ?? [13, 20]))} {...on} />);
  return { user: userEvent.setup(), food, plan, backend, on };
}
const title = () => screen.findByRole("heading", { level: 1 });
const line = async () => within(await screen.findByRole("list", { name: "Tu día" }));

describe("Today with meals", () => {
  it("puts the next meal on top, with its photo and one main action", async () => {
    const { user, food, on } = setup();
    expect(await title()).toHaveTextContent(/^A las 14:00, salmón teriyaki/);
    const hero = screen.getByRole("region", { name: "Comida de hoy" });
    expect(hero.querySelector("img")).toHaveAttribute("src", "/recipe-photos/salmon-teriyaki-plate.jpg");
    // The exercises are for when the session is on top.
    expect(screen.queryByRole("list", { name: "Ejercicios de la sesión" })).not.toBeInTheDocument();
    await user.click(within(hero).getByRole("button", { name: "Cocinar" }));
    expect(on.onCook).toHaveBeenCalledWith({ kind: "meal", id: food.state.meals[1]!.id, name: food.state.meals[1]!.name, eaten: false });
  });

  it("shows the day in order of hour, with what is done marked in words too", async () => {
    setup();
    const items = (await line()).getAllByRole("listitem");
    expect(items.map((i) => i.querySelector("b")!.textContent)).toEqual(["✓ 08:30 Desayuno, ya comida", "14:00 Comida", "18:30 Sesión B", "21:00 Cena"]);
    expect((await line()).getByRole("button", { current: true })).toHaveTextContent("14:00 Comida");
    const eaten = screen.getByRole("region", { name: "Lo que has comido" });
    expect(eaten).toHaveTextContent("390 kcal de 2.150");
    expect(eaten).toHaveTextContent("Y 1.054 kcal en lo que queda planificado");
  });

  it("goes on to the next thing when the meal is eaten, and can undo it", async () => {
    const { user, food } = setup();
    await user.click(await screen.findByRole("button", { name: "Ya me la he comido" }));
    await waitFor(async () => expect(await title()).toHaveTextContent("Hoy toca la sesión B"));
    expect(await title()).toHaveFocus();
    expect(screen.getByRole("button", { name: "Empezar" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Ejercicios de la sesión" })).toBeInTheDocument();
    await user.click((await line()).getByRole("button", { name: /14:00 Comida/ }));
    expect(await title()).toHaveTextContent(/^Ya apuntada: salmón teriyaki/);
    await user.click(screen.getByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("button", { name: "Cocinar" })).toBeInTheDocument();
    expect(food.state.meals[1]!.status).toBe("planned");
  });

  it("stops insisting on a meal two hours later, without recording nor skipping it", async () => {
    const { user, food } = setup({ at: [18, 0] });
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect(food.state.meals[1]!.status).toBe("planned");
    await user.click((await line()).getByRole("button", { name: /14:00 Comida/ }));
    await user.click(await screen.findByRole("button", { name: "Ya me la he comido" }));
    await waitFor(() => expect(food.state.meals[1]!.status).toBe("completed"));
    await waitFor(async () => expect(await title()).toHaveTextContent("Hoy toca la sesión B"));
  });

  it("puts a session without an hour before the meals", async () => {
    setup({ hour: null });
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect((await line()).getAllByRole("listitem")[0]!.querySelector("b")).toHaveTextContent("Sesión B");
  });

  it("shows padel in the day without putting it before the meals", async () => {
    const other = (entries: CalendarEntry[]) => entries.map((e) => (e.date === TODAY ? { ...e, kind: "sport" as const, title: "Pádel", routine_id: null, planned_duration_s: 5400 } : e));
    const { user } = setup({ hour: null, prepare: (p) => void (p.state.entries = other(p.state.entries)) });
    expect(await title()).toHaveTextContent(/^A las 14:00, salmón teriyaki/);
    const padel = (await line()).getAllByRole("listitem")[0]!;
    expect(padel).toHaveTextContent("Pádel90 min");
    await user.click(within(padel).getByRole("button"));
    expect(await title()).toHaveTextContent("Hoy, Pádel");
  });

  it("keeps a workout in progress first, with the day only to look at", async () => {
    const { on, user } = setup({ active: true });
    expect(await title()).toHaveTextContent("Sigue con la sesión A");
    expect((await line()).queryByRole("button")).not.toBeInTheDocument();
    expect((await line()).getAllByRole("listitem")).toHaveLength(4);
    await user.click(screen.getByRole("button", { name: "Continuar" }));
    expect(on.onContinue).toHaveBeenCalled();
  });

  it("changes the meal that comes next", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("button", { name: "Cambiarla" }));
    await user.click(await screen.findByRole("button", { name: /^Mejillones/ }));
    await waitFor(async () => expect(await title()).toHaveTextContent(/^A las 14:00, mejillones/));
  });

  it("warns about a food that the user no longer eats", async () => {
    const food = mockFoodState({ meals: DAY });
    food.state.meals[1]!.blocked_foods = ["salmón"];
    setup({ handlers: { get_food_day: food.handlers.get_food_day! } });
    expect(await screen.findByText("Lleva salmón, que no encaja con lo que comes. Cámbiala por otra.")).toBeInTheDocument();
  });

  it("is the one of always while Comida is not set up", async () => {
    const { backend } = setup({ state: NEEDS_SETUP });
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect(screen.queryByRole("list", { name: "Tu día" })).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Lo que has comido" })).not.toBeInTheDocument();
    expect(backend.callsTo("get_food_day")).toHaveLength(0);
  });

  it("keeps the session when the meals cannot be read, and says they are missing", async () => {
    setup({
      handlers: {
        get_food_day: () => {
          throw { kind: "unavailable", field: null, message: "No se han podido abrir los datos de Comida." };
        },
      },
    });
    expect(await screen.findByRole("alert")).toHaveTextContent("Faltan tus comidas");
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect(screen.getByRole("button", { name: "Empezar" })).toBeEnabled();
  });

  it("says that the training is missing when only the plan fails", async () => {
    setup({
      handlers: {
        get_plan: () => {
          throw { kind: "internal", field: null, message: "No se ha podido leer el plan." };
        },
      },
    });
    expect(await title()).toHaveTextContent(/^A las 14:00/);
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido leer el plan.");
  });

  it("offers to create the meals of an empty day", async () => {
    const { user } = setup({ meals: [] });
    await user.click(await screen.findByRole("button", { name: "Crear mis comidas" }));
    expect((await line()).getAllByRole("listitem")).toHaveLength(4);
  });

  it("still offers the training plan when a meal is on top", async () => {
    const { user, on } = setup({ withPlan: false });
    expect(await title()).toHaveTextContent(/^A las 14:00/);
    await user.click(within(screen.getByRole("region", { name: "Tu plan" })).getByRole("button", { name: "Ver el plan" }));
    expect(on.onOpenPlan).toHaveBeenCalled();
  });

  it("logs a food that was not planned, by eye, and leaves the plan alone", async () => {
    const { user, backend, food } = setup();
    await user.click(await screen.findByRole("button", { name: "Apuntar algo" }));
    const layer = await screen.findByRole("dialog", { name: "Apuntar algo" });
    await user.click(within(layer).getByRole("button", { name: "Apuntarlo" }));
    expect(await within(layer).findByRole("alert")).toHaveTextContent("Añade al menos un alimento.");
    await user.type(within(layer).getByLabelText("Añadir un ingrediente"), "plátano");
    await user.click(await within(layer).findByRole("button", { name: /^Plátanos, maduro/ }));
    await user.click(within(layer).getByRole("button", { name: "A ojo" }));
    await user.click(within(layer).getByRole("button", { name: "Apuntarlo" }));
    expect(await screen.findByText("Apuntado.")).toBeInTheDocument();
    const log = backend.callsTo("food_log")[0]!.args.log as FoodLogInput;
    expect(log).toMatchObject({ what: { kind: "foods" }, date: TODAY, estimated: true });
    expect(log.items!.map((i) => i.ingredient.foodId)).toEqual([FOOD.ids.banana]);
    expect(food.state.meals[1]!.status).toBe("planned");
  });

  it("warns about what the user does not eat, and lets them log it", async () => {
    const draft = structuredClone(FOOD.draft_recipe);
    Object.assign(draft.evaluation.lines[0]!, { name: "Yogur", blocked: "Lleva leche" });
    const { user } = setup({ handlers: { food_get_log_draft: () => draft, food_log: () => ({ date: TODAY, warnings: ["Yogur: lleva leche."] }) } });
    await user.click(await screen.findByRole("button", { name: "Apuntar algo" }));
    const layer = await screen.findByRole("dialog", { name: "Apuntar algo" });
    await user.click(within(layer).getByRole("button", { name: "Una receta" }));
    await user.click((await within(layer).findByRole("list", { name: "Para apuntar" })).querySelector("button")!);
    expect(await within(layer).findByRole("note")).toHaveTextContent("Yogur: lleva leche. Puedes apuntarlo igual.");
    await user.click(within(layer).getByRole("button", { name: "Apuntarlo" }));
    expect(await screen.findByText("Apuntado. Yogur: lleva leche.")).toBeInTheDocument();
  });

  it("changes what was eaten of a planned meal, compared with the plan", async () => {
    const { user, backend, food } = setup();
    await user.click(await screen.findByRole("button", { name: "No la comí tal cual" }));
    const layer = await screen.findByRole("dialog", { name: "Lo que has comido" });
    await user.click(await within(layer).findByRole("button", { name: "Cambiar ingredientes" }));
    const beans = within(layer).getByLabelText("Cantidad de Judía mungo cocida");
    await user.clear(beans);
    await user.type(beans, "150");
    expect(await within(layer).findByText("Eran 260 g")).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Quitar Huevo" }));
    expect(within(layer).getByLabelText("Día")).toBeDisabled();
    await user.click(within(layer).getByRole("button", { name: "Apuntarlo" }));
    await waitFor(() => expect(backend.callsTo("food_log")).toHaveLength(1));
    const log = backend.callsTo("food_log")[0]!.args.log as FoodLogInput;
    expect(log.what).toEqual({ kind: "planned", meal_id: food.state.meals[1]!.id });
    // Each one keeps the ingredient of the plan it stands for.
    expect(log.items!.map((i) => [i.ingredient.quantity.amount, i.planned])).toEqual([[150, 0], [80, 2], [24, 3], [10, 4]]);
  });
});
