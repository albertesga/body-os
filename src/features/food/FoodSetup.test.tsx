import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, NEEDS_SETUP, REVIEWS, SCHEDULES, type FoodOptions } from "../../test/foodFixtures";
import { FoodSettingsPanel } from "../settings/FoodSettingsPanel";
import { FoodGate } from "./FoodGate";

type Handlers = Record<string, (a: Record<string, unknown>) => unknown>;

/** Thursday 10. */
function setup(o: FoodOptions & { handlers?: Handlers } = {}) {
  const food = mockFoodState(o);
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...o.handlers });
  const onOpenWeek = vi.fn();
  render(
    <FoodGate title="Recetas" today="2026-12-10" onOpenWeek={onOpenWeek}>
      {() => <h1>La pantalla</h1>}
    </FoodGate>,
  );
  return { user: userEvent.setup(), food, backend, onOpenWeek };
}
type User = ReturnType<typeof userEvent.setup>;
const press = async (user: User, name: string | RegExp) => user.click(await screen.findByRole("button", { name }));
const answerGoal = async (user: User) => {
  await press(user, /^Mantenerme/);
  await press(user, /^Bastante/);
};

describe("Food setup", () => {
  it("asks three questions, without the weight again, and saves only at the end", async () => {
    const { user, backend, onOpenWeek } = setup({ state: NEEDS_SETUP });
    expect(await screen.findByRole("heading", { level: 1, name: "¿Qué quieres conseguir?" })).toBeInTheDocument();
    expect(screen.queryByLabelText(/Peso|Edad|Altura/)).not.toBeInTheDocument();
    await answerGoal(user);
    expect(await screen.findByLabelText("kcal al día")).toHaveValue("2450");
    await press(user, "Siguiente");
    await screen.findByRole("heading", { level: 1, name: "¿Hay algo que no comas?" });
    await press(user, "Siguiente");
    await screen.findByRole("heading", { level: 1, name: "¿Cómo comes y cocinas?" });
    expect(backend.callsTo("complete_food_setup")).toHaveLength(0);
    await press(user, "4 comidas al día");
    await press(user, "Guardar");
    await waitFor(() => expect(backend.callsTo("complete_food_setup")).toHaveLength(1));
    expect(backend.callsTo("complete_food_setup")[0]!.args.setup).toMatchObject({
      goal: "weight_maintenance", activity_level: "active_moderate", energy_kcal: 2450, protein_g: 120, meal_times: ["08:30", "14:00", "17:30", "21:00"],
    });
    await press(user, "Crear mis comidas");
    await waitFor(() => expect(onOpenWeek).toHaveBeenCalled());
  });

  it("does not go on without an answer", async () => {
    const { user, backend } = setup({ state: NEEDS_SETUP });
    await press(user, "Siguiente");
    expect(await screen.findByText("Elige uno.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1, name: "¿Qué quieres conseguir?" })).toBeInTheDocument();
    expect(backend.callsTo("complete_food_setup")).toHaveLength(0);
  });

  it("shows the warnings of the target before saving, without opening anything", async () => {
    const { user } = setup({ state: NEEDS_SETUP });
    await answerGoal(user);
    const kcal = await screen.findByLabelText("kcal al día");
    await user.clear(kcal);
    await user.type(kcal, "1500");
    expect(await screen.findByText(/Es menos de lo que gasta tu cuerpo en reposo/)).toBeVisible();
    expect(screen.getByText(/no sustituye a un profesional/)).toBeVisible();
  });

  it("does not save an amount that is not a number", async () => {
    const { user } = setup({ state: NEEDS_SETUP });
    await answerGoal(user);
    const kcal = await screen.findByLabelText("kcal al día");
    await user.clear(kcal);
    await user.type(kcal, "mucho");
    await press(user, "Siguiente");
    expect(screen.getByRole("alert")).toHaveTextContent("Escribe las dos cantidades con números.");
    expect(screen.getByRole("heading", { level: 1, name: "¿Qué quieres conseguir?" })).toBeInTheDocument();
  });

  it("comes back to the question with the error", async () => {
    const { user } = setup({ state: NEEDS_SETUP });
    await answerGoal(user);
    await screen.findByLabelText("kcal al día");
    await press(user, "Siguiente");
    await press(user, "Siguiente");
    const dinner = await screen.findByLabelText("Cena");
    await user.clear(dinner);
    await user.type(dinner, "07:00");
    await press(user, "Guardar");
    expect(await screen.findByText("Las horas de las comidas tienen que ir en orden.")).toBeInTheDocument();
    expect(dinner).toHaveValue("07:00");
  });

  it("offers the data of Food OS first and copies them", async () => {
    const { user, backend } = setup({ state: { ...NEEDS_SETUP, adoptable: true } });
    expect(await screen.findByRole("heading", { level: 1, name: "¿Traemos lo que tienes en Food OS?" })).toBeInTheDocument();
    await press(user, "Traer mis datos de Food OS");
    expect(await screen.findByRole("heading", { name: "La pantalla" })).toBeInTheDocument();
    expect(backend.callsTo("adopt_food_data")).toHaveLength(1);
  });

  it("says why the data of Food OS cannot be copied and lets start from zero", async () => {
    const fail = () => {
      throw { kind: "invalid_data", field: null, message: "Los datos de Food OS están dañados. No se ha copiado nada." };
    };
    const { user } = setup({ state: { ...NEEDS_SETUP, adoptable: true }, handlers: { adopt_food_data: fail } });
    await press(user, "Traer mis datos de Food OS");
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha copiado nada");
    await press(user, "Empezar de cero");
    expect(await screen.findByRole("heading", { level: 1, name: "¿Qué quieres conseguir?" })).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it("is not offered to minors, nor when it cannot be opened", async () => {
    setup({ state: { ...NEEDS_SETUP, status: "adults_only", message: "Consulta con un profesional sanitario qué necesitas comer." } });
    expect(await screen.findByRole("heading", { name: "Comida es solo para adultos" })).toBeInTheDocument();
    expect(screen.getByText(/Consulta con un profesional/)).toBeInTheDocument();
    expect(screen.queryByRole("button")).not.toBeInTheDocument();
  });

  it("says that the foods are being prepared and opens by itself when they are", async () => {
    const { food } = setup({ state: { data: "preparing" } });
    expect(await screen.findByRole("heading", { name: "Estamos preparando los alimentos" })).toBeInTheDocument();
    food.state.food = { ...food.state.food, data: "ready" };
    expect(await screen.findByRole("heading", { name: "La pantalla" }, { timeout: 3000 })).toBeInTheDocument();
  });

  it("asks to confirm the ingredients before creating the meals", async () => {
    const { user, backend } = setup({ state: NEEDS_SETUP, reviews: REVIEWS });
    await answerGoal(user);
    await screen.findByLabelText("kcal al día");
    await press(user, "Siguiente");
    await press(user, "Leche y lactosa");
    expect(screen.getByText(/te pediremos que confirmes sus ingredientes/)).toBeInTheDocument();
    await press(user, "Siguiente");
    await press(user, "Guardar");
    await press(user, "Revisar ingredientes");
    const layer = await screen.findByRole("dialog", { name: "Confirma los ingredientes" });
    // What depends on the brand is not ticked.
    expect(await within(layer).findByRole("checkbox", { name: /Yogur griego/ })).toBeChecked();
    const chorizo = within(layer).getByRole("checkbox", { name: /Chorizo/ });
    expect(chorizo).not.toBeChecked();
    // Nothing is known about it: that is not the same as having none.
    expect(chorizo).toHaveAccessibleName(/Mira la etiqueta: puede llevar leche/);
    await press(user, "Confirmo estos 2");
    await waitFor(() => expect(backend.callsTo("confirm_ingredient_reviews")).toHaveLength(1));
    expect(backend.callsTo("confirm_ingredient_reviews")[0]!.args.confirmed).toEqual([
      { food_id: "yogurt", origin: "dairy", allergens: ["milk"] },
      { food_id: "rice", origin: "plant", allergens: [] },
    ]);
    expect(await screen.findByRole("heading", { level: 1, name: "¿Llenamos tu semana?" })).toBeInTheDocument();
  });

  it("does not take the week as created when nothing fits", async () => {
    const { user, onOpenWeek } = setup({ state: NEEDS_SETUP, handlers: { fill_meal_week: () => ({ created: 0, replaced: 0, empty: 12 }) } });
    await answerGoal(user);
    await screen.findByLabelText("kcal al día");
    await press(user, "Siguiente");
    await press(user, "Siguiente");
    await press(user, "Guardar");
    await press(user, "Crear mis comidas");
    expect(await screen.findByRole("alert")).toHaveTextContent("Ninguna receta encaja con lo que comes");
    expect(onOpenWeek).not.toHaveBeenCalled();
  });
});

describe("Food settings", () => {
  it("changes the answers and keeps the exact target that was not touched", async () => {
    const food = mockFoodState({ state: { target: { energy_kcal: 2150.4, protein_g: 130.2, carbs_g: 240, fat_g: 72 } } });
    const backend = mockBackend({ profile: PROFILE }, food.handlers);
    const user = userEvent.setup();
    render(<FoodSettingsPanel />);
    expect(await screen.findByLabelText("kcal al día")).toHaveValue("2150");
    await press(user, "Vegetariano");
    await press(user, `${SCHEDULES[2]!.length} comidas al día`);
    await press(user, "Guardar cambios");
    await waitFor(() => expect(backend.callsTo("complete_food_setup")).toHaveLength(1));
    expect(backend.callsTo("complete_food_setup")[0]!.args.setup).toMatchObject({ pattern: "vegetarian", energy_kcal: 2150.4, protein_g: 130.2, meal_times: ["08:30", "14:00", "17:30", "21:00"] });
    // Next to the button, which is the part that is always in view.
    expect(await screen.findByText("Cambios guardados.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Guardar cambios" }).parentElement).toHaveTextContent("Cambios guardados.");
  });

  it("keeps the energy that was being written while another part is looked at", async () => {
    mockBackend({ profile: PROFILE }, mockFoodState().handlers);
    const user = userEvent.setup();
    render(<FoodSettingsPanel />);
    const energy = await screen.findByLabelText("kcal al día");
    await user.clear(energy);
    await user.type(energy, "2300");
    await press(user, "Gustos");
    expect(screen.getByRole("heading", { name: "Gustos y lo que no comes" })).toBeInTheDocument();
    await press(user, "Lo básico");
    expect(screen.getByLabelText("kcal al día")).toHaveValue("2300");
  });

  it("sends to Recetas while it is not set up", async () => {
    mockBackend({ profile: PROFILE });
    render(<FoodSettingsPanel />);
    expect(await screen.findByText(/todavía no está configurada/)).toBeInTheDocument();
  });
});
