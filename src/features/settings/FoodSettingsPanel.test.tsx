import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { FoodImportChoice } from "../../ipc/bindings/food/FoodImportChoice";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState } from "../../test/foodFixtures";
import { FOOD } from "../../test/foodToolsFixtures";
import { SettingsScreen } from "./SettingsScreen";

async function setup(part: "Gustos" | "Reparto" | "Datos", handlers: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const food = mockFoodState();
  const backend = mockBackend({ profile: PROFILE }, { ...food.handlers, ...handlers });
  render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onClose={() => {}} />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Comida" }));
  await user.click(within(await screen.findByRole("group", { name: "Apartados de Comida" })).getByRole("button", { name: part }));
  return { user, food, backend };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const IMPORT: FoodImportChoice = { choice: 9, file: "productos.csv", kind: "foods", new: 2, already: 1, errors: 1, warnings: 0, sample: ["Kéfir"], issues: [{ place: "Fila 4", message: "Falta la energía.", blocks: true }], busy_days: [], license: null };

describe("Tastes and exclusions", () => {
  it("saves what the user likes, a food or a whole kind", async () => {
    const { user, backend } = await setup("Gustos");
    await user.type(await screen.findByLabelText("Un alimento que te gusta"), "plátano");
    await user.click(await screen.findByRole("button", { name: /^Plátanos, maduro/ }));
    await waitFor(() => expect(backend.callsTo("food_set_taste")[0]!.args).toMatchObject({ subject: { kind: "food", food_id: FOOD.ids.banana }, level: "like" }));
    expect(await screen.findByLabelText(/^Cuánto te gusta: Plátanos, maduro/)).toHaveValue("like");
    const group = FOOD.groups[0]!;
    await user.selectOptions(screen.getByLabelText("Un tipo de alimento"), group.id);
    await user.selectOptions(screen.getByLabelText("Cuánto te gusta ese tipo"), "dislike");
    await waitFor(() => expect(backend.callsTo("food_set_taste")[1]!.args).toMatchObject({ subject: { kind: "group", group_id: group.id }, level: "dislike" }));
  });

  it("excludes something until a date, and takes it back", async () => {
    const { user, backend } = await setup("Gustos");
    await user.click(await screen.findByRole("button", { name: "Añadir algo que no comes" }));
    const form = screen.getByRole("form", { name: "Algo que no comes" });
    await user.click(within(form).getByRole("button", { name: "Un origen" }));
    const origins = within(form).getByRole("group", { name: "Orígenes" });
    await user.click(within(origins).getAllByRole("button")[0]!);
    await user.selectOptions(within(form).getByLabelText("Por qué"), "temporary");
    const save = within(form).getByRole("button", { name: "No lo como" });
    expect(save).toBeDisabled();
    fireEvent.change(within(form).getByLabelText("Hasta el"), { target: { value: "2099-01-31" } });
    await user.click(save);
    await waitFor(() => expect(backend.callsTo("food_add_exclusions")[0]!.args.exclusion).toMatchObject({ kind: "temporary", scope: "origin", ends_on: "2099-01-31" }));
    await user.click(await screen.findByRole("button", { name: "Volver a comer Mejillones cocidos" }));
    await waitFor(() => expect(screen.queryByText("Mejillones cocidos")).not.toBeInTheDocument());
  });

  it("suggests nothing until asked, and changes no taste without a yes", async () => {
    const suggestion = { id: "s1", name: "Lentejas", proposed: "like", reason: "La has comido 5 veces." };
    const { user, backend } = await setup("Gustos", { food_set_learning: (a) => ({ ...FOOD.tastes, learning: a.on, suggestions: a.on ? [suggestion] : [] }), food_decide_suggestion: () => ({ ...FOOD.tastes, learning: true, suggestions: [] }) });
    const check = await screen.findByRole("checkbox", { name: "Sugerirme gustos con lo que repito, quito o cambio" });
    expect(check).not.toBeChecked();
    await user.click(check);
    expect(await screen.findByRole("list", { name: "Gustos sugeridos" })).toHaveTextContent("Lentejas: me gustaLa has comido 5 veces.");
    await user.click(button("Aceptar Lentejas"));
    await waitFor(() => expect(backend.callsTo("food_decide_suggestion")[0]!.args).toMatchObject({ id: "s1", accept: true }));
    expect(backend.callsTo("food_set_taste")).toHaveLength(0);
  });
});

describe("Shares and variety", () => {
  it("only saves shares that add up to the whole day", async () => {
    const { user, backend } = await setup("Reparto");
    const form = await screen.findByRole("form", { name: "Reparto entre comidas" });
    const lunch = within(form).getByLabelText(/^Comida/);
    await user.clear(lunch);
    await user.type(lunch, "45");
    expect(within(form).getByRole("status")).toHaveTextContent("Suman 105 %. Sobran 5.");
    const save = within(form).getByRole("button", { name: "Guardar el reparto" });
    expect(save).toBeDisabled();
    const dinner = within(form).getByLabelText(/^Cena/);
    await user.clear(dinner);
    await user.type(dinner, "30");
    await user.click(save);
    await waitFor(() => expect(backend.callsTo("food_save_meal_shares")[0]!.args.pct).toEqual([25, 45, 30]));
    await user.selectOptions(screen.getByLabelText("El mismo plato en una semana"), "3");
    await waitFor(() => expect(backend.callsTo("food_save_rules")[0]!.args.variety).toMatchObject({ max_repeats: 3 }));
  });
});

describe("Data of Comida", () => {
  it("shows what would come in before adding anything", async () => {
    const { user, backend } = await setup("Datos", { food_pick_import: () => IMPORT, food_commit_import: () => ({ kind: "foods", created: 2, skipped: 1, errors: 1 }) });
    await user.click(button("Elegir un fichero"));
    const preview = await screen.findByRole("group", { name: "Lo que hay en productos.csv" });
    expect(preview).toHaveTextContent("productos.csv: 2 alimentos que se pueden añadir, 1 que ya tienes, 1 con un problema.");
    expect(preview).toHaveTextContent("Fila 4: Falta la energía. No entra.");
    expect(backend.callsTo("food_commit_import")).toHaveLength(0);
    await user.click(within(preview).getByRole("button", { name: "Añadir" }));
    expect(await screen.findByText(/^2 alimentos añadidos\./)).toBeInTheDocument();
  });

  it("leaves out the days that already have something, and asks for the licence", async () => {
    const choice: FoodImportChoice = { ...IMPORT, kind: "log", busy_days: ["2026-12-08"], license: { source: "Open Food Facts", license: "ODbL 1.0", attribution: "© colaboradores de Open Food Facts" } };
    const { user, backend } = await setup("Datos", { food_pick_import: () => choice });
    await user.click(button("Elegir un fichero"));
    const preview = await screen.findByRole("group", { name: /^Lo que hay/ });
    expect(within(preview).getByRole("checkbox", { name: "8 de diciembre de 2026" })).not.toBeChecked();
    expect(within(preview).getByRole("button", { name: "Añadir" })).toBeDisabled();
    await user.click(within(preview).getByRole("checkbox", { name: /^Acepto las condiciones/ }));
    await user.click(within(preview).getByRole("button", { name: "Añadir" }));
    await waitFor(() => expect(backend.callsTo("food_commit_import")[0]!.args).toMatchObject({ choice: 9, busyDays: [], acceptLicense: true }));
  });

  it("exports between two dates, and says so when only one is given", async () => {
    const { user, backend } = await setup("Datos");
    const form = screen.getByRole("form", { name: "Exportar" });
    await user.selectOptions(within(form).getByLabelText("Qué"), "log");
    fireEvent.change(within(form).getByLabelText("Desde"), { target: { value: "2026-01-01" } });
    expect(within(form).getByRole("button", { name: "Exportar" })).toBeDisabled();
    fireEvent.change(within(form).getByLabelText("Hasta"), { target: { value: "2026-01-31" } });
    await user.click(within(form).getByRole("button", { name: "Exportar" }));
    await waitFor(() => expect(Object.values(backend.callsTo("food_export_data")[0]!.args)[0]).toEqual({ what: "log", format: "csv", from: "2026-01-01", to: "2026-01-31" }));
  });

  it("restores a copy only with the word, and reads everything again", async () => {
    const { user, backend } = await setup("Datos");
    await user.click(screen.getByText("Copias que ha hecho la app (1)"));
    await user.click(button(/^Restaurar la del/));
    const confirm = await screen.findByRole("button", { name: "Restaurar" });
    expect(confirm).toBeDisabled();
    await user.type(screen.getByLabelText(/RESTAURAR/), "RESTAURAR");
    await user.click(confirm);
    expect(await screen.findByText(/^Copia restaurada\./)).toBeInTheDocument();
    expect(backend.callsTo("food_restore_backup")[0]!.args).toMatchObject({ choice: 3, word: "RESTAURAR" });
  });

  it("deletes only Comida, with a copy unless the user says no", async () => {
    const { user, backend } = await setup("Datos");
    expect(screen.getByText(/Tus entrenos, tus islas y Aprender quedan igual/)).toBeInTheDocument();
    await user.click(button("Borrar los datos…"));
    const confirm = button("Borrar todo");
    await user.type(screen.getByLabelText(/BORRAR TODO/), "borrar");
    expect(confirm).toBeDisabled();
    await user.clear(screen.getByLabelText(/BORRAR TODO/));
    await user.type(screen.getByLabelText(/BORRAR TODO/), "BORRAR TODO");
    await user.click(confirm);
    expect(await screen.findByText("Los datos de Comida se han borrado.")).toBeInTheDocument();
    expect(Object.values(backend.callsTo("food_delete_data")[0]!.args)).toEqual(expect.arrayContaining(["BORRAR TODO", true]));
  });
});
