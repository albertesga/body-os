import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { RecipeCard } from "../../ipc/bindings/RecipeCard";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, REVIEWS, type FoodOptions } from "../../test/foodFixtures";
import { RecipesScreen } from "./RecipesScreen";

async function setup(o: FoodOptions = {}, handlers = {}) {
  const food = mockFoodState(o);
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...handlers });
  const on = { onCook: vi.fn(), onOpenWeek: vi.fn(), onOpenCredits: vi.fn() };
  render(<RecipesScreen state={food.state.food} today="2026-12-10" {...on} />);
  const user = userEvent.setup();
  await screen.findByText(/^\d+ recetas$/);
  return { user, food, backend, on };
}
const dish = (name: RegExp) => screen.getByRole("button", { name });
const names = () => within(screen.getAllByRole("list").find((l) => l.className === "dishes")!).getAllByRole("button").map((b) => b.textContent);

describe("RecipesScreen", () => {
  it("shows each recipe with its photo, minutes, energy and protein", async () => {
    await setup();
    expect(screen.getByText("24 recetas")).toBeInTheDocument();
    const card = dish(/^Salmón teriyaki/);
    expect(card).toHaveTextContent("25 min, 528 kcal, 35 g de proteína");
    expect(card.querySelector("img")).toHaveAttribute("src", "/recipe-photos/salmon-teriyaki-plate.jpg");
  });

  it("puts the name in place of a photo that is missing or does not load", async () => {
    await setup();
    const without = dish(/^Vasito de mango/);
    expect(without.querySelector("img")).toBeNull();
    expect(without.querySelector(".dish-name")).toHaveTextContent(/^Vasito de mango/);
    const card = dish(/^Salmón teriyaki/);
    fireEvent.error(card.querySelector("img")!);
    expect(card.querySelector(".dish-name")).toHaveTextContent(/^Salmón teriyaki/);
  });

  it("puts what the user likes first and what they do not like last, without hiding it", async () => {
    const food = mockFoodState();
    const all = food.handlers.list_recipes!({}) as RecipeCard[];
    const [liked, disliked] = [all.at(-1)!.id, all[0]!.id];
    await setup({}, { list_recipes: () => all.map((r) => ({ ...r, taste: r.id === liked ? 1 : r.id === disliked ? -1 : 0 })) });
    expect(names()).toHaveLength(all.length);
    expect(names()[0]).toContain(all.at(-1)!.name);
    expect(names().at(-1)).toContain(all[0]!.name);
  });

  it("searches by name or ingredient, without accents, and filters by moment and time", async () => {
    const { user } = await setup();
    await user.type(screen.getByRole("searchbox"), "sesamo");
    // Some do not say it in their name.
    expect(names().some((n) => /^Salmón teriyaki/.test(n!))).toBe(true);
    await user.clear(screen.getByRole("searchbox"));
    await user.click(dish(/^Desayuno$/));
    expect(screen.getByText("6 recetas")).toBeInTheDocument();
    expect(dish(/^Tostada de atún/)).toBeInTheDocument();
    await user.click(dish(/^Comida y cena$/));
    await user.click(dish(/^15 minutos o menos$/));
    expect(names().every((n) => Number(/(\d+) min/.exec(n!)![1]) <= 15)).toBe(true);
    await user.type(screen.getByRole("searchbox"), "xyz");
    expect(screen.getByText("Ninguna receta con ese filtro.")).toBeInTheDocument();
  });

  it("opens the sheet with amounts, steps and the credit of its photo", async () => {
    const { user, on } = await setup();
    await user.click(dish(/^Salmón teriyaki/));
    const sheet = await screen.findByRole("dialog", { name: /^Salmón teriyaki/ });
    expect(within(sheet).getByRole("region", { name: "Ingredientes" })).toHaveTextContent("Salmón cocinado130 g");
    expect(within(within(sheet).getByRole("region", { name: "Cómo se hace" })).getAllByRole("listitem")).toHaveLength(4);
    expect(sheet).toHaveTextContent("Foto orientativa: Arnold Gatilao, CC BY 2.0.");
    await user.click(within(sheet).getByRole("button", { name: "Créditos" }));
    expect(on.onOpenCredits).toHaveBeenCalled();
    await user.click(within(sheet).getByRole("button", { name: "Cocinar" }));
    expect(on.onCook).toHaveBeenCalledWith({ kind: "recipe", id: "salmon-teriyaki-plate", name: expect.stringMatching(/^Salmón teriyaki/) });
  });

  it("shows the video of the technique only when it is asked for", async () => {
    const { user } = await setup();
    await user.click(dish(/^Ensalada caprese/));
    const sheet = await screen.findByRole("dialog", { name: /^Ensalada caprese/ });
    expect(sheet.querySelector("video")).toBeNull();
    await user.click(within(sheet).getByRole("button", { name: "Ver la técnica en vídeo" }));
    expect(sheet.querySelector("video")).toHaveAttribute("src", "bodyos-media://localhost/recipe/tomato-salad.mp4");
    expect(sheet).toHaveTextContent("Vídeo de una técnica parecida");
  });

  it("puts a recipe in the week", async () => {
    const { user, backend, on } = await setup();
    await user.click(dish(/^Salmón teriyaki/));
    await user.click(await screen.findByRole("button", { name: "Ponerla en la semana" }));
    await user.selectOptions(screen.getByLabelText("Día"), "Mañana");
    await user.selectOptions(screen.getByLabelText("Comida"), "Cena");
    await user.click(screen.getByRole("button", { name: "Ponerla" }));
    expect(await screen.findByText(/^Puesta el viernes 11, cena, 1 ración\./)).toBeInTheDocument();
    expect(backend.callsTo("plan_recipe")[0]!.args.meal).toEqual({ date: "2026-12-11", slot: 2, recipe_id: "salmon-teriyaki-plate", servings: null, start_min: null, replace_id: null });
    await user.click(screen.getByRole("button", { name: "Ver la semana" }));
    expect(on.onOpenWeek).toHaveBeenCalled();
  });

  it("marks and unmarks what the user likes; a discarded one leaves the gallery", async () => {
    const { user, food } = await setup();
    await user.click(dish(/^Salmón teriyaki/));
    await user.click(await screen.findByRole("button", { name: "Preferida" }));
    await waitFor(() => expect(food.state.marks.get("salmon-teriyaki-plate")).toBe("favorite"));
    expect(await screen.findByText("Saldrá más en tus propuestas.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Preferida", pressed: true }));
    await waitFor(() => expect(food.state.marks.size).toBe(0));
    await user.click(screen.getByRole("button", { name: "No me gusta" }));
    await screen.findByText("No te la volveremos a proponer.");
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    await screen.findByText("23 recetas");
    // It can be found again.
    await user.click(dish(/^Descartadas$/));
    expect(names()).toHaveLength(1);
  });

  it("says why a recipe does not fit and does not let plan it", async () => {
    const { user } = await setup({ blocked: ["salmon-teriyaki-plate"] });
    expect(screen.getByText("23 recetas")).toBeInTheDocument();
    await user.click(dish(/^No encajan contigo$/));
    await user.click(dish(/^No encaja contigo ?Salmón teriyaki/));
    const sheet = await screen.findByRole("dialog", { name: /^Salmón teriyaki/ });
    expect(within(sheet).getByRole("note")).toHaveTextContent("Contiene pescado");
    expect(within(sheet).queryByRole("button", { name: "Ponerla en la semana" })).not.toBeInTheDocument();
    expect(within(sheet).queryByRole("button", { name: "Cocinar" })).not.toBeInTheDocument();
  });

  it("also asks for the ones that only the user's own meals have", async () => {
    const { user } = await setup({ reviews: REVIEWS.slice(2) });
    expect(await screen.findByText("Queda 1 ingrediente por confirmar.")).toBeInTheDocument();
    await user.click(dish(/^Revisar ingredientes$/));
    expect(await screen.findByRole("checkbox", { name: /Chorizo/ })).toBeInTheDocument();
  });

  it("asks to confirm the ingredients of the recipes that wait for it", async () => {
    const { user, backend } = await setup({ reviews: REVIEWS, review: ["chicken-tikka-bowl"] });
    expect(screen.getByText("Hay 1 receta esperando a que confirmes sus ingredientes.")).toBeInTheDocument();
    await user.click(dish(/^Revisar ingredientes$/));
    const layer = await screen.findByRole("dialog", { name: "Confirma los ingredientes" });
    await within(layer).findByText("Chorizo");
    // Correcting one: the brand says it has milk.
    await user.click(within(layer).getByRole("button", { name: "Corregir Chorizo" }));
    await user.click(within(within(layer).getByRole("group", { name: "Alérgenos de Chorizo" })).getByRole("button", { name: "Leche y lactosa" }));
    await user.click(within(layer).getByRole("checkbox", { name: /Chorizo/ }));
    await user.click(within(layer).getByRole("button", { name: "Confirmo estos 3" }));
    await waitFor(() => expect(screen.queryByText(/esperando a que confirmes/)).not.toBeInTheDocument());
    expect(backend.callsTo("confirm_ingredient_reviews")[0]!.args.confirmed).toContainEqual({ food_id: "chorizo", origin: "meat", allergens: ["milk"] });
  });
});
