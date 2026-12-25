import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { DishInput } from "../../ipc/bindings/food/DishInput";
import type { OwnFoodInput } from "../../ipc/bindings/food/OwnFoodInput";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState } from "../../test/foodFixtures";
import { FOOD } from "../../test/foodToolsFixtures";
import { RecipesScreen } from "./RecipesScreen";

type Handlers = Record<string, (a: Record<string, unknown>) => unknown>;

async function setup(tab?: string, handlers: Handlers = {}) {
  const food = mockFoodState();
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...handlers });
  const on = { onCook: vi.fn(), onOpenWeek: vi.fn(), onOpenCredits: vi.fn() };
  render(<RecipesScreen state={food.state.food} today="2026-12-10" {...on} />);
  const user = userEvent.setup();
  if (tab) await user.click(screen.getByRole("button", { name: tab }));
  return { user, food, backend, on };
}
type User = Awaited<ReturnType<typeof setup>>["user"];
const button = (name: string | RegExp) => screen.getByRole("button", { name });
type Calls = { callsTo: (c: string) => { args: unknown }[] };
const lastArgs = (b: Calls, command: string) => b.callsTo(command).at(-1)?.args as Record<string, unknown>;
const lastCall = <T,>(b: Calls, command: string, key: string) => lastArgs(b, command)[key] as T;

describe("Con lo que tengo", () => {
  it("sorts by what they use and says what is missing, and forgets the order without choices", async () => {
    const { user, backend } = await setup();
    await user.click(await screen.findByRole("button", { name: "Con lo que tengo" }));
    const panel = await screen.findByRole("region", { name: "Con lo que tengo" });
    expect(within(panel).getByRole("list", { name: "Ingredientes elegidos" })).toHaveTextContent("Aceite de oliva virgen extra×Pechuga de pollo×");
    const card = await screen.findByRole("button", { name: /^Pollo con tomate y aceitunas/ });
    expect(card).toHaveTextContent("Lleva pechuga de pollo asada y aceite de oliva virgen extra. Te falta tomate triturado, aceitunas, ajo y cuscús cocido.");
    await user.click(within(panel).getByRole("button", { name: "Quitar todos" }));
    expect(await screen.findByText("24 recetas")).toBeInTheDocument();
    expect(lastCall(backend, "food_set_on_hand", "ids")).toEqual([]);
    expect(within(panel).getByLabelText("¿Qué tienes?")).toBeInTheDocument();
  });

  it("adds one by its name and brings what is at home", async () => {
    const { user, backend } = await setup();
    await user.click(await screen.findByRole("button", { name: "Con lo que tengo" }));
    await user.type(await screen.findByLabelText("Añadir otro"), "agua");
    await user.click(button("Aguacate"));
    await waitFor(() => expect(lastCall(backend, "food_set_on_hand", "ids")).toEqual([...FOOD.on_hand.chosen, "avocado"]));
    await user.type(await screen.findByLabelText("Añadir otro"), "dragón");
    expect(screen.getByRole("status")).toHaveTextContent("Ninguna receta usa eso, o no entra en lo que comes.");
    await user.click(button("Usar lo que hay en casa"));
    const home = FOOD.on_hand.choices.filter((c) => c.at_home).map((c) => c.id);
    expect(lastCall(backend, "food_set_on_hand", "ids")).toEqual(home);
  });
});

describe("Mis platos", () => {
  const openBowl = async (user: User) => {
    await user.click(await screen.findByRole("button", { name: /^Bol de pollo y arroz/ }));
    return screen.findByRole("dialog", { name: "Bol de pollo y arroz" });
  };

  it("adds up again when an amount changes, and saves the dish", async () => {
    const { user, backend } = await setup("Mis platos");
    const layer = await openBowl(user);
    const sums = within(layer).getByRole("region", { name: "Por ración" });
    expect(sums).toHaveTextContent("Energía612 kcal");
    expect(within(layer).getByRole("button", { name: "Guardar plato" })).toBeDisabled();
    const rice = within(layer).getByLabelText("Cantidad de Arroz blanco cocido");
    await user.clear(rice);
    await user.type(rice, "80");
    await waitFor(() => expect(sums).toHaveTextContent("Energía482 kcal"));
    await user.click(within(layer).getByRole("button", { name: "Guardar plato" }));
    expect(await within(layer).findByText(/Plato guardado\./)).toBeInTheDocument();
    const dish = lastCall<DishInput>(backend, "food_save_dish", "dish");
    expect(dish.id).toBe(FOOD.dish_bowl.id);
    expect(dish.draft.ingredients.map((i) => i.quantity.amount)).toEqual([150, 80, 120, 10]);
  });

  it("says which food has no value instead of counting it as zero", async () => {
    const e = structuredClone(FOOD.dish_bowl.evaluation);
    e.per_serving.fiber_g = { value: 4, missing: ["Aceite de oliva virgen extra"] };
    const { user } = await setup("Mis platos", { food_get_dish: () => ({ ...FOOD.dish_bowl, evaluation: e }) });
    const sums = within(await openBowl(user)).getByRole("region", { name: "Por ración" });
    expect(sums).toHaveTextContent("Fibraal menos 4 g");
    expect(sums).toHaveTextContent("Fibra: sin dato de Aceite de oliva virgen extra.");
  });

  it("proposes other amounts and changes nothing until they are accepted", async () => {
    const { user, backend } = await setup("Mis platos");
    const layer = await openBowl(user);
    await user.click(within(layer).getByLabelText("No cambiar Brócoli cocido al ajustar"));
    await user.click(within(layer).getByRole("button", { name: "Más proteína" }));
    const proposal = await within(layer).findByRole("group", { name: "Propuesta" });
    const sent = lastArgs(backend, "food_adjust_dish") as { draft: DishInput["draft"]; adjustment: unknown };
    expect(sent.draft.ingredients.map((i) => i.locked)).toEqual([false, false, true, false]);
    expect(within(proposal).getByRole("row", { name: /^Pechuga de pollo asada/ })).toHaveTextContent("150 g195 g");
    expect(within(layer).getByLabelText("Cantidad de Pechuga de pollo asada")).toHaveValue("150");
    await user.click(within(proposal).getByRole("button", { name: "Usar estas cantidades" }));
    expect(within(layer).getByLabelText("Cantidad de Pechuga de pollo asada")).toHaveValue("195");
    expect(backend.callsTo("food_save_dish")).toHaveLength(0);
  });

  it("drops a proposal when the dish changes, so accepting it never undoes the change", async () => {
    const { user } = await setup("Mis platos");
    const layer = await openBowl(user);
    await user.click(within(layer).getByRole("button", { name: "Más proteína" }));
    await within(layer).findByRole("group", { name: "Propuesta" });
    const oil = within(layer).getByLabelText("Cantidad de Aceite de oliva virgen extra");
    await user.clear(oil);
    await user.type(oil, "25");
    expect(within(layer).queryByRole("group", { name: "Propuesta" })).not.toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Más proteína" }));
    expect(await within(layer).findByRole("group", { name: "Propuesta" })).toBeInTheDocument();
    expect(oil).toHaveValue("25");
  });

  it("explains why it cannot be done", async () => {
    const { user } = await setup("Mis platos", {
      food_adjust_dish: () => ({ ...FOOD.adjusted, draft: null, after: null, lines: [], reasons: ["Con estos ingredientes no se llega a la proteína."], gaps: [] }),
    });
    const layer = await openBowl(user);
    await user.click(within(layer).getByRole("button", { name: "Más proteína" }));
    const proposal = await within(layer).findByRole("group", { name: "Propuesta" });
    expect(proposal).toHaveTextContent("No se puede con estos ingredientes.Con estos ingredientes no se llega a la proteína.");
    expect(within(proposal).queryByRole("button", { name: "Usar estas cantidades" })).not.toBeInTheDocument();
  });

  it("makes a version of a recipe, which stays the same", async () => {
    const { user, backend } = await setup();
    await user.click(await screen.findByRole("button", { name: /^Salmón teriyaki/ }));
    await user.click(await screen.findByRole("button", { name: "Hacer mi versión" }));
    const layer = await screen.findByRole("dialog", { name: FOOD.dish_from_recipe.name });
    expect(layer).toHaveTextContent("La receta sigue igual.");
    await user.click(within(layer).getByRole("button", { name: "Guardar plato" }));
    await waitFor(() => expect(backend.callsTo("food_save_dish")).toHaveLength(1));
    expect(lastCall<DishInput>(backend, "food_save_dish", "dish")).toMatchObject({ id: null, recipe_id: FOOD.dish_from_recipe.recipe_id });
  });

  it("offers to update the pending meals with the version of before", async () => {
    const { user, food, backend } = await setup("Mis platos", {
      food_save_dish: (a) => ({ ...(food.handlers.food_save_dish!(a) as object), outdated_meals: 2 }),
    });
    const layer = await openBowl(user);
    await user.type(within(layer).getByLabelText("Nombre"), " grande");
    await user.click(within(layer).getByRole("button", { name: "Guardar plato" }));
    expect(await within(layer).findByText(/2 comidas pendientes tienen la versión de antes/)).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Actualizarlas" }));
    await waitFor(() => expect(backend.callsTo("food_update_dish_meals")).toHaveLength(1));
  });

  it("archives a dish, which leaves the list but can come back", async () => {
    const { user } = await setup("Mis platos");
    const layer = await openBowl(user);
    await user.click(within(layer).getByRole("button", { name: "Archivar" }));
    expect(await within(layer).findByText(/Está archivado/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    await waitFor(() => expect(screen.getByRole("list", { name: "Mis platos" })).not.toHaveTextContent("Bol de pollo"));
    await user.click(button("Archivados"));
    expect(screen.getByRole("list", { name: "Mis platos" })).toHaveTextContent("Bol de pollo y arroz");
  });

  it("proposes dishes as a calculation, and opens one without saving it", async () => {
    const { user, backend } = await setup("Mis platos");
    await user.click(await screen.findByRole("button", { name: "Proponme un plato" }));
    await user.click(button("Usar lo que tengo en casa"));
    await user.click(button("Ver propuestas"));
    const found = await screen.findByRole("region", { name: "Propuestas" });
    expect(found).toHaveTextContent("No es una receta probada");
    // They can be below a low window: the focus goes to them.
    await waitFor(() => expect(within(found).getByRole("heading", { name: "Propuestas" })).toHaveFocus());
    expect(backend.callsTo("food_propose_dishes")).toHaveLength(1);
    await user.click(within(found).getAllByRole("button", { name: /Abrir$/ })[0]!);
    expect(await screen.findByRole("heading", { name: "Nuevo plato" })).toBeInTheDocument();
    expect(screen.getByLabelText("Nombre")).toHaveValue(FOOD.proposals.dishes[0]!.name);
    expect(backend.callsTo("food_save_dish")).toHaveLength(0);
  });

  it("says why there is none, without loosening what was asked", async () => {
    const { user } = await setup("Mis platos", { food_propose_dishes: () => ({ dishes: [], currency: "€", reasons: ["Ninguno baja de 5 minutos."] }) });
    await user.click(await screen.findByRole("button", { name: "Proponme un plato" }));
    await user.click(button("Ver propuestas"));
    expect(await screen.findByRole("region", { name: "Propuestas" })).toHaveTextContent("Ningún plato cumple todoNinguno baja de 5 minutos.");
  });
});

describe("Alimentos", () => {
  it("finds without accents or capitals, and filters the ones of the user", async () => {
    const { user } = await setup("Alimentos");
    const list = await screen.findByRole("list", { name: "Alimentos" });
    await waitFor(() => expect(list).toHaveTextContent("Queso fresco batido"));
    await user.type(screen.getByLabelText("Buscar un alimento"), "PLATANO");
    await waitFor(() => expect(list).toHaveTextContent("Plátanos"));
    expect(list).not.toHaveTextContent("Queso fresco batido");
    await user.clear(screen.getByLabelText("Buscar un alimento"));
    await user.click(button("Míos"));
    await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
    expect(list).toHaveTextContent("Tuyo");
  });

  it("keeps the filter just chosen when the rest of the previous list arrives late", async () => {
    let late: (() => void) | undefined;
    const search = mockFoodState().handlers.food_search_foods!;
    const { user } = await setup("Alimentos", {
      food_search_foods: (a) => {
        const q = a.query as { offset: number; filter: string | null };
        if (q.offset === 0) return { ...(search(a) as object), has_more: q.filter === null };
        return new Promise((done) => (late = () => done({ foods: (search({ query: { ...q, offset: 0 } }) as { foods: object[] }).foods.map((f, i) => ({ ...f, id: `late-${i}`, name: `Tarde ${i}` })), has_more: false })));
      },
    });
    await user.click(await screen.findByRole("button", { name: "Ver más" }));
    await user.click(button("Míos"));
    const list = screen.getByRole("list", { name: "Alimentos" });
    await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
    late!();
    await new Promise((r) => setTimeout(r, 20));
    expect(within(list).getAllByRole("listitem")).toHaveLength(1);
    expect(list).not.toHaveTextContent("Tarde");
  });

  it("shows «sin dato» for what the source does not give, with its source", async () => {
    const { user } = await setup("Alimentos");
    await user.type(await screen.findByLabelText("Buscar un alimento"), "pechuga");
    await user.click(await screen.findByRole("button", { name: /pechuga, solo carne/ }));
    const has = await screen.findByRole("region", { name: "Lo que tiene" });
    expect(within(has).getByRole("row", { name: /^Proteína/ })).toHaveTextContent("31 g");
    expect(within(has).getByRole("row", { name: /^Carbohidratos disponibles/ })).toHaveTextContent("sin dato");
    expect(has).toHaveTextContent("Fuente: USDA FoodData Central");
  });

  it("changes how much there is or the minutes without touching the note or the taste", async () => {
    const sheet = { ...FOOD.sheet, home_note: "En el congelador" };
    const { user, backend } = await setup("Alimentos", { food_get_food: () => structuredClone(sheet) });
    await user.type(await screen.findByLabelText("Buscar un alimento"), "pechuga");
    await user.click(await screen.findByRole("button", { name: /pechuga, solo carne/ }));
    const home = await screen.findByRole("region", { name: "En casa" });
    expect(home).toHaveTextContent("Tienes 500 g. En el congelador.");
    const amount = within(home).getByLabelText(/^Cuánto hay/);
    await user.clear(amount);
    await user.type(amount, "300");
    await user.click(within(home).getByRole("button", { name: "Cambiar" }));
    await waitFor(() => expect(lastArgs(backend, "food_set_pantry")).toEqual({ foodId: FOOD.ids.chicken, quantity: 300, note: "En el congelador" }));
    const time = screen.getByRole("region", { name: "Tiempo de preparación" });
    const minutes = within(time).getByLabelText(/^Minutos que te lleva/);
    await user.clear(minutes);
    await user.type(minutes, "12");
    await user.click(within(time).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(lastCall(backend, "food_set_opinion", "opinion")).toEqual({ level: null, prep_minutes: 12 }));
  });

  it("saves a food by serving, leaving empty what the label does not say", async () => {
    const { user, backend } = await setup("Alimentos", {
      food_check_label: () => ({ warnings: ["La energía no cuadra con los macros."], energy_from_macros: 120 }),
    });
    await user.click(button("Nuevo alimento"));
    await user.type(screen.getByLabelText("Nombre"), "Kéfir");
    await user.click(button("Por ración"));
    await user.type(screen.getByLabelText(/^Energía/), "63");
    expect(await screen.findByText(/La energía no cuadra con los macros/)).toBeInTheDocument();
    await user.click(button("Guardar alimento"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe cuánto pesa la ración.");
    await user.type(screen.getByLabelText(/^Una ración son/), "125");
    await user.click(button("Guardar alimento"));
    await waitFor(() => expect(backend.callsTo("food_save_own_food")).toHaveLength(1));
    const f = lastCall<OwnFoodInput>(backend, "food_save_own_food", "food");
    expect(f).toMatchObject({ name: "Kéfir", serving_size: 125, nutrients: [{ code: "energy_kcal", value: 63 }] });
  });

  it("corrects an included food as one of the user", async () => {
    const { user, backend } = await setup("Alimentos");
    await user.type(await screen.findByLabelText("Buscar un alimento"), "pechuga");
    await user.click(await screen.findByRole("button", { name: /pechuga, solo carne/ }));
    await user.click(await screen.findByRole("button", { name: "Corregir sus datos" }));
    expect(screen.getByText(/lo que ya has comido y las recetas de la app no cambian/)).toBeInTheDocument();
    await user.click(button("Guardar alimento"));
    await waitFor(() => expect(lastCall(backend, "food_save_own_food", "corrects")).toBe(FOOD.ids.chicken));
  });
});

describe("Cocinar para varios días", () => {
  it("joins the same food of several meals, and says there are no minutes", async () => {
    const { user, backend } = await setup("Cocinar para varios días");
    const what = await screen.findByRole("region", { name: "Qué cocinar" });
    const lentils = within(what).getByText(/^Hervir lentejas$/).closest("li")!;
    expect(lentils).toHaveTextContent("640 g ya cocinadoSin minutos");
    expect(lentils).toHaveTextContent("Para 2 comidas");
    await user.click(button("Una semana"));
    expect(lastArgs(backend, "food_get_cooking_plan")).toEqual({ from: "2026-12-10", to: "2026-12-16" });
  });

  it("keeps what is cooked with its day and no made-up limit", async () => {
    const { user, backend } = await setup("Cocinar para varios días");
    await user.click(await screen.findByRole("button", { name: "Guardar Arroz integral como preparado" }));
    const form = screen.getByRole("form", { name: "Guardar Arroz integral" });
    expect(within(form).getByLabelText(/^Cuánto ha salido/)).toHaveValue("540");
    expect(within(form).getByLabelText(/^Gastar antes del/)).toHaveValue("");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    const ready = await screen.findByRole("region", { name: "Ya preparado" });
    await waitFor(() => expect(ready).toHaveTextContent("Arroz integral540 g, nevera, cocinado el jueves 10"));
    expect(lastArgs(backend, "food_save_prepared")).toMatchObject({ prepared: { use_by: null, cooked_on: "2026-12-10" } });
    await user.click(button("Lentejas: tirado"));
    await waitFor(() => expect(ready).not.toHaveTextContent("Lentejas"));
    expect(lastArgs(backend, "food_finish_prepared")).toEqual({ id: 1, end: "thrown_away" });
  });

  it("says the days of the source or that it gives none, and only opens it when pressed", async () => {
    const { user, backend } = await setup("Cocinar para varios días");
    const what = await screen.findByRole("region", { name: "Qué cocinar" });
    const beans = within(what).getByText(/^Hervir alubias rojas$/).closest("li")!;
    expect(beans).toHaveTextContent("Nevera: 3–4 días, la regla general de las sobras. Congelador: 3–4 meses (calidad).");
    const rice = within(what).getByText(/arroz integral$/).closest("li")!;
    expect(rice).toHaveTextContent("Nevera: la fuente no da un número de días");
    // Honey is not a leftover: nothing is said of it.
    const honey = within(what).getByText(/miel$/).closest("li")!;
    expect(honey).not.toHaveTextContent("Nevera");
    expect(backend.callsTo("food_open_keeping_source")).toHaveLength(0);
    await user.click(within(beans).getByText("Para 1 comida"));
    await user.click(beans.querySelector<HTMLButtonElement>(".keeping .link-text")!);
    expect(backend.callsTo("food_open_keeping_source")).toHaveLength(1);
  });

  it("says who gives the temperatures, and not to taste the food", async () => {
    await setup("Cocinar para varios días");
    const fold = (await screen.findByText("Enfriar, guardar y recalentar")).closest("details")!;
    expect(fold).toHaveTextContent(/Nevera a 4 °C.*FoodSafety\.gov/);
    expect(fold).toHaveTextContent("No pruebes la comida para saber si está bien");
  });

  it("without pending meals sends to the week", async () => {
    const { user, on } = await setup("Cocinar para varios días", { food_get_cooking_plan: () => ({ ...FOOD.cooking, meals: 0, tasks: [], minutes: 0, without_minutes: 0 }) });
    await user.click(await screen.findByRole("button", { name: "Ver la semana" }));
    expect(on.onOpenWeek).toHaveBeenCalled();
  });
});
