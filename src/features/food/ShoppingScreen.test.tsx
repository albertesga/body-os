import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, type FoodOptions } from "../../test/foodFixtures";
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
});
