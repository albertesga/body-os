import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { NutritionWeek } from "../../ipc/bindings/NutritionWeek";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState } from "../../test/foodFixtures";
import { NutritionScreen } from "./NutritionScreen";

/** Thursday 10: breakfast eaten (390 kcal), lunch planned (528 kcal), 2,150 kcal a day. */
function setup(change: (w: NutritionWeek) => NutritionWeek = (w) => w) {
  const food = mockFoodState({ meals: [["2026-12-10", 0, "overnight-oats-kiwi", "completed"], ["2026-12-10", 1, "salmon-teriyaki-plate"]] });
  const week = food.handlers.get_nutrition_week!;
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, get_nutrition_week: (a) => change(week(a) as NutritionWeek) });
  render(<NutritionScreen state={food.state.food} today="2026-12-10" />);
  return { user: userEvent.setup(), food, backend };
}
const energy = () => screen.findByRole("region", { name: "Energía, en kcal" });
const thursday = (w: NutritionWeek, patch: Partial<NutritionWeek["days"][0]>) => ({ ...w, days: w.days.map((d) => (d.date === "2026-12-10" ? { ...d, ...patch } : d)) });

describe("NutritionScreen", () => {
  it("tells what was eaten from what is planned and says the total of both", async () => {
    setup();
    const chart = await energy();
    const day = within(chart).getByRole("button", { name: "jueves 10: 918 kcal", pressed: true });
    expect(day.querySelectorAll("i")).toHaveLength(2);
    expect(day.querySelectorAll("i[data-planned]")).toHaveLength(1);
    expect(within(chart).getByRole("status")).toHaveTextContent("Jueves 10: 918 kcal, 1.232 kcal por debajo de tu objetivo de 2.150 kcal. Comido: 390 kcal. Planificado: 528 kcal.");
  });

  it("reads another day with the pointer or the keyboard, and has the numbers in a table", async () => {
    const { user } = setup();
    const chart = await energy();
    await user.hover(within(chart).getByRole("button", { name: /^lunes 7/ }));
    expect(within(chart).getByRole("status")).toHaveTextContent(/^Lunes 7: 0 kcal/);
    await user.click(within(chart).getByText("Ver los números"));
    expect(within(chart).getByRole("row", { name: "jueves 10 390 kcal 528 kcal 2.150 kcal" })).toBeInTheDocument();
  });

  it("shows how far a day above the target is, without judging it", async () => {
    setup((w) => thursday(w, { energy_kcal: { target: 2000, eaten: 2210, planned: 0, eaten_partial: false, planned_partial: false } }));
    const chart = await energy();
    expect(within(chart).getByRole("status")).toHaveTextContent("210 kcal por encima de tu objetivo");
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(/exceso|mal |demasiado|fallo/i);
  });

  it("says when a value is partial, and never shows a missing one as zero", async () => {
    setup((w) => thursday(w, { protein_g: { target: 130, eaten: 11, planned: null, eaten_partial: true, planned_partial: true } }));
    const chart = await screen.findByRole("region", { name: "Proteína, en gramos" });
    expect(within(chart).getByRole("status")).toHaveTextContent("Jueves 10: al menos 11 g");
    expect(within(chart).getByRole("status")).toHaveTextContent("Planificado: sin datos");
    expect(within(chart).getByText(/^\* Suma parcial/)).toBeVisible();
  });

  it("shows the notice that it does not replace a professional and changes the target", async () => {
    const { user, backend } = setup();
    expect(await screen.findByText(/no sustituye a un profesional/)).toBeVisible();
    expect(screen.getByText(/2\.150 kcal y 130 g de proteína/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cambiar objetivo" }));
    const kcal = await screen.findByLabelText("kcal al día");
    await user.clear(kcal);
    await user.type(kcal, "2300");
    await waitFor(() => expect(screen.getByRole("button", { name: "Guardar" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByText(/2\.300 kcal y 130 g de proteína/)).toBeInTheDocument();
    expect(backend.callsTo("save_food_target")[0]!.args).toEqual({ energyKcal: 2300, proteinG: 130 });
  });

  it("offers the new target when the profile changed, with the one of before", async () => {
    const after = {
      estimate_low_kcal: 2200, estimate_high_kcal: 2400, suggested_kcal: 2300, suggested_protein_g: 125, energy_kcal: 2300, protein_g: 125, carbs_g: 260, fat_g: 76, method: "", warnings: [],
    };
    const { user, backend } = setup((w) => ({ ...w, recalculation: { before: { energy_kcal: 2150, protein_g: 130, carbs_g: 240, fat_g: 72 }, after } }));
    expect(await screen.findByText(/Ahora tienes 2\.150 kcal y 130 g de proteína; con los datos de hoy saldrían 2\.300 kcal y 125 g/)).toBeInTheDocument();
    expect(backend.callsTo("save_food_target")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "Usar el nuevo" }));
    await waitFor(() => expect(backend.callsTo("save_food_target")[0]!.args).toEqual({ energyKcal: 2300, proteinG: 125 }));
  });
});
