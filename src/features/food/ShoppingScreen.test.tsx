import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ShoppingWeek } from "../../ipc/bindings/ShoppingWeek";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, type FoodOptions } from "../../test/foodFixtures";
import { FOOD } from "../../test/foodToolsFixtures";
import { ShoppingScreen } from "./ShoppingScreen";

const TWICE: FoodOptions["meals"] = [["2026-12-10", 1, "salmon-teriyaki-plate"], ["2026-12-11", 1, "salmon-teriyaki-plate"]];

function setup(o: FoodOptions = { meals: TWICE }, handlers = {}) {
  const food = mockFoodState(o);
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...handlers });
  const user = userEvent.setup();
  render(<ShoppingScreen today="2026-12-10" />);
  return { user, food, backend };
}
afterEach(() => vi.restoreAllMocks());

describe("ShoppingScreen", () => {
  it("groups the week by section with each food once and its total", async () => {
    setup();
    const grains = await screen.findByRole("region", { name: "Pan, arroz y pasta" });
    expect(within(grains).getAllByRole("listitem")).toHaveLength(1);
    expect(grains).toHaveTextContent("Arroz blanco280 g ya cocinado");
    expect(screen.getByRole("region", { name: "Verdura" })).toHaveTextContent("Col200 g");
    expect(screen.getByText(/^Semana del 7 al 13 de diciembre\. 0 de 7 en el carro$/)).toBeInTheDocument();
  });

  it("ticks at once, and takes the tick back if it is not saved", async () => {
    let ok = true;
    const { user } = setup(undefined, {
      set_shopping_item: () => {
        if (!ok) throw { kind: "internal", field: null, message: "No se ha guardado." };
        return null;
      },
    });
    const rice = await screen.findByRole("checkbox", { name: /Arroz blanco/ });
    await user.click(rice);
    expect(rice).toBeChecked();
    expect(screen.getByText(/1 de 7 en el carro/)).toBeInTheDocument();
    ok = false;
    await user.click(rice);
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha guardado.");
    expect(rice).toBeChecked();
  });

  it("adds something of the user and removes a line", async () => {
    const { user } = setup();
    await user.type(await screen.findByLabelText("Añadir algo más"), "Café{Enter}");
    expect(await screen.findByRole("checkbox", { name: "Café" })).toBeInTheDocument();
    expect(screen.getByLabelText("Añadir algo más")).toHaveValue("");
    await user.click(screen.getByRole("button", { name: "Quitar Miel de la lista" }));
    await waitFor(() => expect(screen.queryByRole("checkbox", { name: /Miel/ })).not.toBeInTheDocument());
  });

  it("copies what is still to buy as text", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("checkbox", { name: /Arroz blanco/ }));
    await user.click(screen.getByRole("button", { name: "Copiar la lista" }));
    expect(await screen.findByText("Lista copiada.")).toBeInTheDocument();
    const text = await navigator.clipboard.readText();
    expect(text).toContain("- Miel");
    expect(text).not.toContain("Arroz");
  });

  it("copies the old way when the clipboard is refused, and says so when neither works", async () => {
    const { user } = setup();
    vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("NotAllowedError"));
    const old = vi.fn(() => true);
    document.execCommand = old;
    await user.click(await screen.findByRole("button", { name: "Copiar la lista" }));
    expect(await screen.findByText("Lista copiada.")).toBeInTheDocument();
    old.mockReturnValue(false);
    await user.click(screen.getByRole("button", { name: "Copiar la lista" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido copiar la lista.");
  });

  it("says that nothing is pending when the meals were eaten, and keeps what the user added", async () => {
    const { user, food } = setup();
    await user.type(await screen.findByLabelText("Añadir algo más"), "Café");
    await user.click(screen.getByRole("button", { name: "Añadir" }));
    expect(await screen.findByText("Café")).toBeInTheDocument();
    for (const m of food.state.meals) m.status = "completed";
    await user.click(screen.getByRole("button", { name: "La próxima" }));
    await screen.findByText(/^Semana del 14 al 20/);
    await user.click(screen.getByRole("button", { name: "Esta semana" }));
    expect(await screen.findByText("Café")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "No hay comidas que comprar" })).toBeInTheDocument();
    expect(screen.getByText(/0 de 1 en el carro/)).toBeInTheDocument();
  });

  it("offers to create the meals of a week without them", async () => {
    const { user, backend } = setup({});
    expect(await screen.findByRole("heading", { name: "No hay comidas que comprar" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "La próxima" }));
    await screen.findByText(/^Semana del 14 al 20/);
    await user.click(await screen.findByRole("button", { name: "Crear mis comidas" }));
    expect(await screen.findByRole("region", { name: "Verdura" })).toBeInTheDocument();
    expect(backend.callsTo("fill_meal_week")[0]!.args).toEqual({ date: "2026-12-14", today: "2026-12-10", replace: false });
  });

  it("does not count what is already at home, and says how much there is", async () => {
    const food = mockFoodState({ meals: TWICE });
    setup(undefined, {
      get_shopping_list: (a: Record<string, unknown>) => {
        const w = food.handlers.get_shopping_list!(a) as ShoppingWeek;
        return { ...w, items: w.items.map((i) => (i.name === "Miel" ? { ...i, at_home: true } : i.name === "Col" ? { ...i, home_amount: 50 } : i)) };
      },
    });
    expect(await screen.findByRole("checkbox", { name: /Miel/ })).toBeDisabled();
    expect(screen.getByText(/0 de 6 en el carro$/)).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Verdura" })).toHaveTextContent("Ya tienes 50 g en casa");
  });

  it("says that there is some at home when nobody wrote how much", async () => {
    const food = mockFoodState({ meals: TWICE });
    setup(undefined, {
      get_shopping_list: (a: Record<string, unknown>) => {
        const w = food.handlers.get_shopping_list!(a) as ShoppingWeek;
        return { ...w, items: w.items.map((i) => ({ ...i, home_unknown: i.name === "Arroz blanco" })) };
      },
    });
    const rice = (await screen.findByRole("checkbox", { name: /Arroz blanco/ })).closest("li")!;
    expect(rice).toHaveTextContent("En casa hay algo, sin saber cuánto");
  });

  it("keeps at home what is ticked, and says what it could not keep", async () => {
    const { user, backend } = setup(undefined, { food_store_shopping: () => ({ stored: 1, skipped: ["col"], list: null }) });
    expect(screen.queryByRole("button", { name: "Guardar en casa" })).not.toBeInTheDocument();
    await user.click(await screen.findByRole("checkbox", { name: /Arroz blanco/ }));
    await user.click(screen.getByRole("button", { name: "Guardar en casa" }));
    expect(await screen.findByText("1 cosa guardada en casa. Sin guardar col: no se sabe cuánto es tal como se compra.")).toBeInTheDocument();
    expect(backend.callsTo("food_store_shopping")[0]!.args).toEqual({ date: "2026-12-07" });
  });

  it("does not keep as ticked what was stored if later more is needed", async () => {
    const { user, food, backend } = setup();
    const rice = () => screen.findByRole("checkbox", { name: /Arroz blanco/ });
    await user.click(await rice());
    // Stored, and the list says that it is pending again.
    food.state.ticked.clear();
    await user.click(screen.getByRole("button", { name: "Guardar en casa" }));
    await waitFor(() => expect(backend.callsTo("get_shopping_list")).toHaveLength(2));
    await waitFor(async () => expect(await rice()).not.toBeChecked());
    expect(screen.queryByRole("button", { name: "Guardar en casa" })).not.toBeInTheDocument();
  });

  it("puts back what was removed", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("button", { name: "Quitar Miel de la lista" }));
    await user.click(await screen.findByRole("button", { name: "Volver a poner Miel" }));
    expect(await screen.findByRole("checkbox", { name: /Miel/ })).toBeInTheDocument();
  });

  it("saves the list in a file, and says nothing when it is cancelled", async () => {
    let name: string | null = null;
    const { user, backend } = setup(undefined, { food_save_shopping_list: () => name });
    await user.click(await screen.findByText("Guardar la lista en un fichero"));
    await user.click(screen.getByRole("button", { name: "Como texto" }));
    expect(screen.queryByText(/^Guardada como/)).not.toBeInTheDocument();
    name = "compra.csv";
    await user.click(screen.getByRole("button", { name: "Para hoja de cálculo" }));
    expect(await screen.findByText("Guardada como «compra.csv».")).toBeInTheDocument();
    expect(backend.callsTo("food_save_shopping_list").map((c) => c.args.format)).toEqual(["text", "csv"]);
  });

  it("tells which meals ask for a food, and lets the user fix the amount and go back", async () => {
    const { user, backend } = setup();
    await user.click(await screen.findByRole("button", { name: "Detalle de Arroz blanco" }));
    const layer = await screen.findByRole("dialog", { name: "Arroz blanco" });
    expect(within(within(layer).getByRole("region", { name: "Para qué es" })).getAllByRole("listitem").length).toBeGreaterThan(0);
    const amount = within(layer).getByLabelText(/^Poner otra cantidad/);
    await user.clear(amount);
    await user.type(amount, "1000");
    await user.click(within(layer).getByRole("button", { name: "Fijar" }));
    expect(await within(layer).findByLabelText(/^Cantidad puesta por ti/)).toHaveValue("1000");
    await user.click(within(layer).getByRole("button", { name: "Volver a la calculada" }));
    expect(await within(layer).findByLabelText(/^Poner otra cantidad/)).toBeInTheDocument();
    expect(backend.callsTo("food_fix_shopping_item").map((c) => c.args.quantity)).toEqual([1000, null]);
  });

  it("writes a price, and never looks for one", async () => {
    const { user, backend } = setup();
    await user.click(await screen.findByRole("button", { name: "Detalle de Arroz blanco" }));
    const price = await screen.findByRole("region", { name: "Precio" });
    await user.type(within(price).getByLabelText("Precio por kilo"), "2,5");
    await user.click(within(price).getByRole("button", { name: "Guardar precio" }));
    await waitFor(() => expect(backend.callsTo("food_add_price")[0]!.args.price).toMatchObject({ price: 2.5, per: "kg", date: "2026-12-10" }));
  });

  it("says what there is at home, with or without an amount", async () => {
    const { user, backend } = setup();
    await user.click(screen.getByRole("button", { name: "En casa" }));
    const home = await screen.findByRole("region", { name: "Lo que hay" });
    expect(home).toHaveTextContent("Aceite de oliva virgen extraHay, sin saber cuánto. Abierto");
    await user.click(within(home).getByRole("button", { name: "Pechuga de pollo asada: gastado" }));
    await waitFor(() => expect(home).not.toHaveTextContent("Pechuga"));
    expect(backend.callsTo("food_remove_pantry")[0]!.args).toMatchObject({ used: true });
    await user.type(screen.getByLabelText("Añadir algo que tienes"), "plátano");
    await user.click(await screen.findByRole("button", { name: /^Plátanos, maduro/ }));
    const form = screen.getByRole("form", { name: /en casa$/ });
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(backend.callsTo("food_set_pantry")[0]!.args).toMatchObject({ foodId: FOOD.ids.banana, quantity: null }));
    expect(home).toHaveTextContent("Plátanos");
  });

  it("adds up only what has a price, and says how many are missing", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Gasto" }));
    expect(await screen.findByText("al menos 1,16 €, faltan 43 precios")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Por día" })).toHaveTextContent("Lunes 7sin precios");
    expect(screen.getByText(/Es una estimación/)).toBeInTheDocument();
  });

  it("without prices asks for them instead of saying zero", async () => {
    const none = { value: null, currency: null, mixed_currency: false, priced: 0, total: 12 };
    const { user } = setup(undefined, { food_get_costs: () => ({ ...FOOD.costs, meals: none, shopping: none, days: [], dishes: [] }) });
    await user.click(screen.getByRole("button", { name: "Gasto" }));
    expect(await screen.findByRole("heading", { name: "Aún no has escrito ningún precio" })).toBeInTheDocument();
    expect(document.body).not.toHaveTextContent("0 €");
  });
});
