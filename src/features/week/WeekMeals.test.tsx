import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { WeekPlan } from "../../ipc/bindings/WeekPlan";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, type FoodOptions } from "../../test/foodFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { WeekScreen } from "./WeekScreen";

const THURSDAY: FoodOptions["meals"] = [["2026-12-10", 0, "overnight-oats-kiwi", "completed"], ["2026-12-10", 1, "salmon-teriyaki-plate"], ["2026-12-10", 2, "chickpea-cod-stew"]];

/** Thursday 10 at 13:20. */
async function setup(o: FoodOptions = { meals: THURSDAY }, change?: (w: WeekPlan) => WeekPlan, handlers: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const plan = mockPlanState({ withPlan: true, today: "2026-12-10" });
  const food = mockFoodState(o);
  const week = mockWeekState(plan, [], food);
  const get = week.handlers.get_week!;
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers, ...food.handlers, ...(change && { get_week: (a) => change(get(a) as WeekPlan) }), ...handlers });
  const onCook = vi.fn();
  const onStudy = vi.fn();
  render(<WeekScreen today="2026-12-10" now={() => new Date(2026, 11, 10, 13, 20)} onStarted={vi.fn()} onCook={onCook} onStudy={onStudy} />);
  await screen.findByRole("heading", { name: "Tiempo de la semana" });
  return { user: userEvent.setup(), food, week, backend, onCook, onStudy };
}
const block = (name: RegExp) => screen.findByRole("button", { name });
const LUNCH = /^Salmón teriyaki.*, jueves 10, de 14:00 a 14:30$/;
const DINNER = /^Potaje de garbanzos.*, jueves 10, de 21:00 a 21:30$/;
const panel = () => screen.getByRole("region", { name: "Comida" });

/** The seven columns measure 100 px each, from 06:00 (y = 0) at 1 px per minute. */
const at = (day: number, min: number) => ({ clientX: day * 100 + 50, clientY: min - 360, button: 0 });
function drag(el: Element, from: ReturnType<typeof at>, to: ReturnType<typeof at>) {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => ({ left: 0, top: 0, width: 700, height: 1080, right: 700, bottom: 1080, x: 0, y: 0, toJSON: () => ({}) }));
  fireEvent.pointerDown(el, from);
  fireEvent.pointerMove(window, to);
  fireEvent.pointerUp(window, to);
}
afterEach(() => vi.restoreAllMocks());

describe("Meals in the week", () => {
  it("shows them on their day and hour, half an hour each, and what is already eaten", async () => {
    await setup();
    const lunch = await block(LUNCH);
    expect(lunch.dataset.short).toBe("true");
    expect(lunch.querySelector(".wk-grip")).toBeNull();
    expect(await block(/^Avena remojada.*de 08:30 a 09:00, ya comida$/)).toHaveTextContent("✓");
    expect(screen.getByText("3 planificadas, 1 ya comida.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Editar el tema Comida" })).toHaveTextContent("1 h 30 min");
  });

  it("opens one with its photo, its servings and the way to cook it", async () => {
    const { user, onCook, food } = await setup();
    await user.click(await block(LUNCH));
    expect(panel().querySelector("img")).toHaveAttribute("src", "/recipe-photos/salmon-teriyaki-plate.jpg");
    expect(panel()).toHaveTextContent("Comida, 528 kcal, 35 g de proteína");
    await user.click(within(panel()).getByRole("button", { name: "Media ración más" }));
    expect(await within(panel()).findByText("1,5 raciones")).toBeInTheDocument();
    expect(panel()).toHaveTextContent("792 kcal");
    await user.click(within(panel()).getByRole("button", { name: "Cocinar" }));
    expect(onCook).toHaveBeenCalledWith({ kind: "meal", id: food.state.meals[1]!.id, name: food.state.meals[1]!.name, eaten: false });
  });

  it("moves a dinner to another day and hour, and it is still a dinner", async () => {
    const { food, backend } = await setup();
    drag(await block(DINNER), at(3, 1260), at(4, 1230));
    expect(await block(/^Potaje de garbanzos.*, viernes 11, de 20:30 a 21:00$/)).toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo("move_meal")).toHaveLength(1));
    expect(backend.callsTo("move_meal")[0]!.args).toMatchObject({ date: "2026-12-11", startMin: 1230 });
    expect(food.state.meals.find((m) => m.recipe_id === "chickpea-cod-stew")).toMatchObject({ slot_name: "Cena", servings: 1 });
  });

  it("does not move one that was eaten, nor make any of them longer", async () => {
    const { user, backend } = await setup();
    drag(await block(/^Avena remojada/), at(3, 510), at(4, 600));
    (await block(LUNCH)).focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    expect(backend.callsTo("move_meal")).toHaveLength(0);
    await user.keyboard("{ArrowDown}");
    expect(await block(/^Salmón teriyaki.*de 14:15 a 14:45$/)).toHaveFocus();
  });

  it("moves it from the form and says why when it cannot be saved", async () => {
    const { user, food } = await setup();
    await user.click(await block(LUNCH));
    fireEvent.change(within(panel()).getByLabelText("Hora"), { target: { value: "15:05" } });
    // The grid shows it before saving.
    expect(await block(/^Salmón teriyaki.*de 15:05 a 15:35$/)).toBeInTheDocument();
    await user.click(within(panel()).getByRole("button", { name: "Guardar la hora" }));
    await waitFor(() => expect(food.state.meals.find((m) => m.recipe_id === "salmon-teriyaki-plate")!.start_min).toBe(905));
    fireEvent.change(await within(panel()).findByLabelText("Hora"), { target: { value: "23:45" } });
    await user.click(within(panel()).getByRole("button", { name: "Guardar la hora" }));
    expect(await within(panel()).findByRole("alert")).toHaveTextContent("La hora no es válida.");
    expect(within(panel()).getByLabelText("Hora")).toHaveValue("15:05");
  });

  it("changes the recipe and keeps the day and the hour", async () => {
    const { user, backend } = await setup();
    await user.click(await block(LUNCH));
    await user.click(within(panel()).getByRole("button", { name: "Cambiar" }));
    const options = await screen.findByRole("dialog", { name: /^Cambiar Salmón teriyaki/ });
    expect(within(options).queryByRole("button", { name: /^Salmón teriyaki/ })).not.toBeInTheDocument();
    await user.click(await within(options).findByRole("button", { name: /^Mejillones/ }));
    expect(await block(/^Mejillones.*, jueves 10, de 14:00 a 14:30$/)).toBeInTheDocument();
    expect(backend.callsTo("plan_recipe")[0]!.args.meal).toMatchObject({ slot: 1, recipe_id: "mussels-tomato", start_min: null });
    expect(await within(panel()).findByRole("heading", { name: /^Mejillones/ })).toBeInTheDocument();
  });

  it("records it as eaten and undoes it", async () => {
    const { user, food } = await setup();
    await user.click(await block(LUNCH));
    await user.click(within(panel()).getByRole("button", { name: "Ya me la he comido" }));
    await user.click(await within(panel()).findByRole("button", { name: "Deshacer" }));
    expect(await within(panel()).findByRole("button", { name: "Cocinar" })).toBeInTheDocument();
    expect(food.state.meals.find((m) => m.recipe_id === "salmon-teriyaki-plate")!.status).toBe("planned");
  });

  it("skips it, and it stops counting", async () => {
    const { user } = await setup();
    await user.click(await block(LUNCH));
    await user.click(within(panel()).getByRole("button", { name: "Hoy me la salto" }));
    expect(await block(/^Salmón teriyaki.*, saltada$/)).toBeInTheDocument();
    await user.click(within(panel()).getByRole("button", { name: "Volver a dejarla pendiente" }));
    expect(await block(LUNCH)).toBeInTheDocument();
  });

  it("removes it with the keyboard and brings it back", async () => {
    const { user, food } = await setup();
    food.state.meals[1]!.servings = 1.5;
    (await block(LUNCH)).focus();
    await user.keyboard("{Delete}");
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    expect(await block(LUNCH)).toBeInTheDocument();
    expect(food.state.meals.find((m) => m.recipe_id === "salmon-teriyaki-plate")).toMatchObject({ start_min: 840, slot: 1, servings: 1.5 });
  });

  it("brings back the very same meal, also one of a dish of the user, or says why not", async () => {
    let fails = true;
    const { user, food, backend } = await setup(undefined, undefined, {
      restore_meal: (a) => {
        if (fails) throw { kind: "unavailable", field: null, message: "No se han podido guardar los datos." };
        return food.handlers.restore_meal!(a);
      },
    });
    const id = food.state.meals[1]!.id;
    Object.assign(food.state.meals[1]!, { name: "Lentejas de la abuela", recipe_id: null, dish_id: 7, start_min: 855, status: "skipped" });
    await user.click(screen.getByRole("button", { name: "Semana anterior" }));
    await user.click(screen.getByRole("button", { name: "Semana siguiente" }));
    const lentils = /^Lentejas de la abuela, jueves 10, de 14:15.*, saltada$/;
    (await block(lentils)).focus();
    await user.keyboard("{Delete}");
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se han podido guardar los datos.");
    fails = false;
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    expect(await block(lentils)).toBeInTheDocument();
    expect(backend.callsTo("restore_meal").map((c) => c.args)).toEqual([{ id }, { id }]);
  });

  it("fills the empty meals from today and leaves the past alone", async () => {
    const { user, food } = await setup({});
    expect(screen.getByText("Esta semana no tiene comidas.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Crear mis comidas" }));
    expect(await screen.findByText("12 comidas en tu semana")).toBeInTheDocument();
    expect(food.state.meals.every((m) => m.date >= "2026-12-10")).toBe(true);
    await user.click(screen.getByRole("button", { name: "Semana anterior" }));
    expect(await screen.findByText("Esta semana no tiene comidas.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Crear mis comidas" })).not.toBeInTheDocument();
  });

  it("asks before another proposal, which keeps what the user chose", async () => {
    const { user, food, backend } = await setup();
    food.state.meals[2]!.generated = false;
    await user.click(screen.getByRole("button", { name: "Otra propuesta" }));
    const ask = await screen.findByRole("alertdialog", { name: "Confirmar cambio" });
    expect(backend.callsTo("fill_meal_week")).toHaveLength(0);
    await user.click(within(ask).getByRole("button", { name: "Hacerlo igualmente" }));
    await waitFor(() => expect(backend.callsTo("fill_meal_week")[0]!.args.replace).toBe(true));
    expect(await block(DINNER)).toBeInTheDocument();
    expect(await block(/^Avena remojada.*ya comida$/)).toBeInTheDocument();
  });

  it("tells what the user does not eat from what is waiting to be confirmed", async () => {
    const { user } = await setup(undefined, (w) => ({
      ...w,
      meals: w.meals.map((m) => (m.slot === 1 ? { ...m, blocked_foods: ["salmón"], unconfirmed_foods: ["arroz"] } : { ...m, unconfirmed_foods: ["ajo", "arroz", "comino", "caldo"] })),
    }));
    expect(screen.getByText("Una comida lleva algo que no comes. Ábrela y cámbiala.")).toBeInTheDocument();
    await user.click(await block(LUNCH));
    expect(within(panel()).getByRole("note")).toHaveTextContent("Lleva salmón, que no encaja con lo que comes.");
    await user.click(await block(DINNER));
    expect(within(panel()).getByRole("note")).toHaveTextContent("Falta confirmar los alérgenos de ajo, arroz, comino y 1 más.");
  });

  it("says when no recipe fits", async () => {
    const { user } = await setup({ blocked: [...new Set(mockFoodState().handlers.list_recipes!({}) as { id: string }[])].map((r) => r.id) });
    await user.click(screen.getByRole("button", { name: "Crear mis comidas" }));
    expect(await screen.findByText(/^Ninguna receta encaja con lo que comes/)).toBeInTheDocument();
  });

  it("proposes hours that leave the meals alone", async () => {
    // Dinner at 18:00: the usual hour of the session is taken.
    const { user, food } = await setup();
    food.state.meals[2]!.start_min = 1080;
    await user.click(screen.getByRole("button", { name: "Proponer horas" }));
    const proposed = await screen.findByRole("img", { name: /^Propuesta: Sesión B, jueves 10/ });
    expect(proposed).not.toHaveAccessibleName(/de 18:00/);
  });

  it("shows the islands and says that the meals are missing when they cannot be read", async () => {
    await setup({}, (w) => ({ ...w, meals_status: "failed" }));
    expect(screen.getByRole("alert")).toHaveTextContent("No se han podido leer tus comidas.");
    expect(screen.getByRole("heading", { name: "Por colocar" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Crear mis comidas" })).not.toBeInTheDocument();
  });

  it("says nothing about meals until Comida is set up", async () => {
    await setup({}, (w) => ({ ...w, meals_status: "off" }));
    expect(screen.queryByRole("heading", { name: "Comidas" })).not.toBeInTheDocument();
  });

  it("repeats a meal on other days, and asks before changing the ones that have something", async () => {
    const { user, backend } = await setup(undefined, undefined, { food_repeat_meal: (a) => (a.replace ? { created: 1, replaced: 2, kept: [] } : { created: 1, replaced: 0, kept: ["2026-12-12"] }) });
    await user.click(await block(LUNCH));
    await user.click(within(panel()).getByRole("button", { name: "Repetirla otros días" }));
    const layer = await screen.findByRole("dialog", { name: /^Repetir Salmón/ });
    await user.click(within(layer).getByRole("button", { name: "sábado 12" }));
    await user.click(within(layer).getByRole("button", { name: "viernes 11" }));
    await user.click(within(layer).getByRole("button", { name: "Repetirla" }));
    expect(await within(layer).findByText(/Puesta en 1 día/)).toBeInTheDocument();
    expect(within(layer).getByRole("region", { name: "Días ocupados" })).toHaveTextContent("sábado 12: ya hay algo en comida. Se ha quedado como estaba.");
    await user.click(within(layer).getByRole("button", { name: "Cambiar lo que esté pendiente" }));
    await waitFor(() => expect(backend.callsTo("food_repeat_meal").map((c) => [c.args.dates, c.args.replace])).toEqual([[["2026-12-11", "2026-12-12"], false], [["2026-12-12"], true]]));
    // The day had two things: it is still one day.
    expect(await within(layer).findByText("Puesta en 1 día.")).toBeInTheDocument();
    expect(within(layer).queryByRole("region", { name: "Días ocupados" })).not.toBeInTheDocument();
  });

  it("puts a dish of the user in the place of a meal", async () => {
    const { user, backend, food } = await setup();
    const id = food.state.meals[1]!.id;
    await user.click(await block(LUNCH));
    await user.click(within(panel()).getByRole("button", { name: "Cambiar" }));
    await user.click(await screen.findByRole("button", { name: "Mis platos" }));
    await user.click(await screen.findByRole("button", { name: /^Mis lentejas/ }));
    expect(await block(/^Mis lentejas, jueves 10, de 14:00/)).toBeInTheDocument();
    expect(backend.callsTo("food_plan_dish")[0]!.args.meal).toMatchObject({ date: "2026-12-10", slot: 1, replace_id: id });
  });

  it("uses a template of a week, and says what stayed and what does not fit", async () => {
    const { user, backend } = await setup(undefined, undefined, { food_use_template: () => ({ created: 6, replaced: 2, kept: 1, warnings: ["Bol de gambas: lleva crustáceos. No se ha puesto."] }) });
    await user.click(await screen.findByRole("button", { name: "Plantillas" }));
    const layer = await screen.findByRole("dialog", { name: "Plantillas" });
    await user.click(await within(layer).findByRole("button", { name: "Usar Semana normal" }));
    await user.click(within(layer).getByRole("button", { name: "Ponerla" }));
    expect(await within(layer).findByText("6 comidas puestas. 1 ya estaba puesta y se queda.")).toBeInTheDocument();
    expect(layer).toHaveTextContent("Bol de gambas: lleva crustáceos. No se ha puesto.");
    expect(backend.callsTo("food_use_template")[0]!.args.template).toMatchObject({ date: "2026-12-07", weeks: 1, weekdays: null, replace: false });
  });

  it("saves a day as a template, and deleting one leaves the meals it put", async () => {
    const { user, backend } = await setup();
    await user.click(await screen.findByRole("button", { name: "Plantillas" }));
    const layer = await screen.findByRole("dialog", { name: "Plantillas" });
    await user.click(await within(layer).findByRole("button", { name: "Un día" }));
    await user.type(within(layer).getByLabelText("Nombre"), "Jueves");
    await user.click(within(layer).getByRole("button", { name: "Guardar plantilla" }));
    expect(await within(layer).findByText("«Jueves» guardada.")).toBeInTheDocument();
    expect(backend.callsTo("food_save_template")[0]!.args.template).toEqual({ name: "Jueves", kind: "day", date: "2026-12-10" });
    await user.click(within(layer).getByRole("button", { name: "Borrar Jueves" }));
    expect(within(layer).getByText("Las comidas que ya puso siguen en la Semana.")).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Sí, borrar Jueves" }));
    await waitFor(() => expect(within(layer).getByRole("list", { name: "Tus plantillas" })).not.toHaveTextContent("Jueves"));
  });
});
