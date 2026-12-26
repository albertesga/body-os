import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { FoodDayDetail } from "../../ipc/bindings/food/FoodDayDetail";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState } from "../../test/foodFixtures";
import { FOOD } from "../../test/foodToolsFixtures";
import { NutritionScreen } from "./NutritionScreen";

type Handlers = Record<string, (a: Record<string, unknown>) => unknown>;

function setup(handlers: Handlers = {}) {
  const food = mockFoodState({ meals: [["2026-12-10", 0, "overnight-oats-kiwi", "completed"]] });
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...handlers });
  render(<NutritionScreen state={food.state.food} today="2026-12-10" />);
  return { user: userEvent.setup(), food, backend };
}
const withDay = (change: (d: FoodDayDetail) => void): Handlers => {
  const day = structuredClone(FOOD.day);
  change(day);
  return { food_get_day_detail: () => day };
};
type User = ReturnType<typeof setup>["user"];
const openDay = async (user: User) => {
  await user.click((await screen.findAllByRole("button", { name: "Ver hoy entero" }))[0]!);
  return screen.findByRole("dialog", { name: "Jueves 10" });
};
const button = (name: string | RegExp) => screen.getByRole("button", { name });

describe("Detail of a day", () => {
  it("says what is still to log, and an amount with foods without the value as a minimum", async () => {
    const { user } = setup(withDay((d) => {
      Object.assign(d.nutrients.find((n) => n.code === "iron")!, { value: 5.2, foods_with_data: 4, foods: 6, target: 11 });
      d.nutrients = d.nutrients.map((n) => (n.code === "zinc" ? { ...n, value: null, foods_with_data: 0 } : n));
    }));
    const layer = await openDay(user);
    expect(within(layer).getByRole("note")).toHaveTextContent("Día incompleto. Sin apuntar ni saltar: comida y cena.");
    const nutrients = within(layer).getByRole("region", { name: "Vitaminas y minerales" });
    expect(nutrients).toHaveTextContent("Hierroal menos 5,2 mg, dato de 4 de 6 alimentosObjetivo: 11 mg");
    expect(within(nutrients).getByRole("row", { name: /^Zinc/ })).toHaveTextContent("sin datos");
    // Without a target there is only the amount.
    expect(within(nutrients).getByRole("row", { name: /^Calcio/ })).toHaveTextContent(/^Calcio158,03 mg$/);
  });

  it("adds a note, corrects what was logged and cancels it without deleting it", async () => {
    const { user, backend } = setup();
    const layer = await openDay(user);
    await user.type(within(layer).getByRole("textbox", { name: "Añadir una nota" }), "Comí fuera");
    await user.click(within(within(layer).getByRole("form", { name: "Añadir una nota" })).getByRole("button", { name: "Guardar" }));
    expect(await within(layer).findByText("Comí fuera")).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Corregir Plátano" }));
    const form = await screen.findByRole("dialog", { name: "Corregir lo apuntado" });
    expect(await within(form).findByLabelText("Día")).toHaveValue("2026-12-10");
    await user.clear(within(form).getByLabelText("Hora"));
    await user.type(within(form).getByLabelText("Hora"), "17:00");
    await user.click(within(form).getByRole("button", { name: "Guardar el cambio" }));
    await waitFor(() => expect(backend.callsTo("food_correct_log")[0]!.args).toMatchObject({ id: 60, change: { start_min: 1020, items: null, servings: null } }));
    await user.click(await within(layer).findByRole("button", { name: "Anular Plátano" }));
    expect(within(layer).getByText("Deja de contar, pero se conserva como anulado.")).toBeInTheDocument();
    expect(backend.callsTo("food_void_log")).toHaveLength(0);
    await user.click(within(layer).getByRole("button", { name: "Sí, anular Plátano" }));
    await waitFor(() => expect(within(layer).queryByText("Plátano")).not.toBeInTheDocument());
    expect(backend.callsTo("food_void_log")[0]!.args.id).toBe(60);
  });

  it("tells what changed from the plan", async () => {
    const { user } = setup(withDay((d) => {
      Object.assign(d.eaten[0]!.foods[0]!, { change: "quantity", quantity: 150, planned_quantity: 260 });
      Object.assign(d.eaten[0]!.foods[1]!, { change: "removed" });
    }));
    const layer = await openDay(user);
    expect(layer).toHaveTextContent("Judía mungo cocida: 150 g (eran 260 g)");
    expect(layer).toHaveTextContent("Huevo (quitado)");
  });
});

describe("Evolution", () => {
  it("averages only the days with something logged, and says how many", async () => {
    const { user, backend } = setup();
    await user.click(button("Evolución"));
    expect(await screen.findByText(/Apuntaste 22 días de 30, 6 incompletos\. En ellos falta algo por apuntar, así que la media se queda corta\.$/)).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Media al día" })).toHaveTextContent("Energía1.895 kcalObjetivo: 2.159 kcal");
    expect(screen.getByRole("region", { name: "Cerca de tus objetivos" })).toHaveTextContent("Solo cuentan los días completos.");
    await user.click(button("3 meses"));
    expect(backend.callsTo("food_get_trends").at(-1)!.args).toMatchObject({ period: "days90", today: "2026-12-10" });
  });

  it("reads the numbers again after logging the same thing twice", async () => {
    const { user, backend } = setup();
    await user.click(button("Evolución"));
    const reads = () => backend.callsTo("food_get_trends").length;
    await waitFor(() => expect(reads()).toBe(1));
    for (const n of [2, 3]) {
      await user.click(button("Apuntar algo"));
      const layer = await screen.findByRole("dialog");
      await user.click(within(layer).getByRole("button", { name: "Una receta" }));
      await user.click((await within(layer).findByRole("list", { name: "Para apuntar" })).querySelector("button")!);
      await user.click(await within(await screen.findByRole("dialog")).findByRole("button", { name: "Apuntarlo" }));
      await waitFor(() => expect(reads()).toBe(n));
    }
  });

  it("without records explains how to start instead of drawing zeros", async () => {
    const { user } = setup({ food_get_trends: () => ({ ...FOOD.trends, days_logged: 0 }) });
    await user.click(button("Evolución"));
    expect(await screen.findByRole("heading", { name: "Nada apuntado en ese periodo" })).toBeInTheDocument();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });
});

describe("Reports", () => {
  it("shows the week and saves it, without going past today", async () => {
    let name: string | null = null;
    const { user, backend } = setup({ food_save_report: () => name });
    await user.click(button("Informes"));
    expect(await screen.findByRole("heading", { name: /^Comida · del 7 de diciembre al 13/ })).toBeInTheDocument();
    expect(button("Siguiente")).toBeDisabled();
    // Cancelled in the dialog: nothing to say.
    await user.click(button("Guardar en PDF"));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    name = "comida-2026-12-07-2026-12-13.pdf";
    await user.click(button("Guardar en PDF"));
    expect(await screen.findByRole("status")).toHaveTextContent(name);
    await user.click(button("Anterior"));
    await waitFor(() => expect(backend.callsTo("food_get_report").at(-1)!.args).toMatchObject({ period: "week", date: "2026-12-03" }));
    await user.click(button("Un mes"));
    await user.click(button("Anterior"));
    await waitFor(() => expect(backend.callsTo("food_get_report").at(-1)!.args).toMatchObject({ period: "month", date: "2026-11-01" }));
  });
});

describe("Other targets", () => {
  it("saves one target and leaves the others empty, with who gives the reference", async () => {
    const { user, backend } = setup({ food_get_targets: () => ({ ...FOOD.targets, extra: { carbs_g: null, fat_g: null, fiber_g: null, vegetables_g: null, fruit_g: null, micronutrients: [] } }) });
    await user.click(await screen.findByText("Añadir otros objetivos"));
    const form = screen.getByRole("form", { name: "Otros objetivos" });
    expect(form).toHaveTextContent("Referencia para adultos: 25 g (EFSA, 2010)");
    await user.type(within(form).getByLabelText(/^Fibra/), "30");
    await user.selectOptions(within(form).getByLabelText(/^Añadir una vitamina/), "iron");
    const save = within(form).getByRole("button", { name: "Guardar objetivos" });
    expect(save).toBeDisabled();
    await user.type(within(form).getByLabelText(/^Hierro/), "11");
    await user.click(save);
    await waitFor(() => expect(backend.callsTo("food_save_extra_targets")[0]!.args.extra).toEqual({ carbs_g: null, fat_g: null, fiber_g: 30, vegetables_g: null, fruit_g: null, micronutrients: [{ code: "iron", amount: 11 }] }));
  });

  it("adds to the days with training only what the user writes, and can be turned off", async () => {
    const { user, backend } = setup({ food_get_targets: () => ({ ...FOOD.targets, training: null }) });
    await user.click(await screen.findByText("Días que entrenas"));
    const form = screen.getByRole("form", { name: "Días que entrenas" });
    const check = within(form).getByRole("checkbox", { name: "Comer más los días con sesión en Cuerpo" });
    expect(check).not.toBeChecked();
    await user.click(check);
    expect(within(form).getByLabelText(/^Energía de más/)).toHaveValue("");
    await user.type(within(form).getByLabelText(/^Energía de más/), "200");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(backend.callsTo("food_save_rules")[0]!.args.training).toEqual({ energy_kcal: 200, carbs_g: null }));
    await user.click(await screen.findByRole("checkbox", { name: "Comer más los días con sesión en Cuerpo" }));
    await waitFor(() => expect(backend.callsTo("food_save_rules")[1]!.args.training).toBeNull());
  });

  it("says that a day has more because of the training, and what was repeated", async () => {
    const food = mockFoodState();
    const { user } = setup({
      get_nutrition_week: (a) => {
        const w = food.handlers.get_nutrition_week!(a) as { days: { date: string }[] };
        return { ...w, days: w.days.map((d) => (d.date === "2026-12-10" ? { ...d, training: { energy_kcal: 200, carbs_g: null } } : d)), variety: ["Lentejas estofadas sale 5 veces: más de las 3 que querías."] };
      },
    });
    expect(await screen.findByText(/Lentejas estofadas sale 5 veces/)).toBeInTheDocument();
    expect(await openDay(user)).toHaveTextContent("Este día lleva 200 kcal más, por tu entreno.");
  });
});
