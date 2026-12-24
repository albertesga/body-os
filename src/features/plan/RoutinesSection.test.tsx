import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { CATALOG, PROFILE, mockBackend } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { shiftRange } from "./RoutineBuilder";
import { nextVariantName, RoutinesSection } from "./RoutinesSection";

async function setup(opts: Parameters<typeof mockPlanState>[0] = {}) {
  const user = userEvent.setup();
  const plan = mockPlanState(opts);
  const backend = mockBackend({ profile: PROFILE }, plan.handlers);
  render(<RoutinesSection catalog={CATALOG} today="2026-12-08" />);
  await screen.findByRole("heading", { name: "Mis rutinas" });
  return { user, plan, backend };
}

/** Opens the full-screen builder for a routine; without a name, for a new one. */
async function build(user: ReturnType<typeof userEvent.setup>, name?: string) {
  await user.click(screen.getByRole("button", { name: name ? `Editar ${name}` : "Crear rutina" }));
  const layer = screen.getByRole("dialog", { name: name ? `Editar ${name}` : "Crear rutina" });
  await within(layer).findByRole("list", { name: "Ejercicios" });
  const form = within(layer).getByRole("form", { name: "Tu rutina" });
  return { layer, form, tap: (tile: string) => user.click(within(within(layer).getByRole("list", { name: "Ejercicios" })).getByRole("button", { name: tile })) };
}
const savedItems = (backend: ReturnType<typeof mockBackend>, cmd = "save_routine_version") => (backend.callsTo(cmd)[0]!.args.input as { items: RoutineItem[] }).items;

/** The range shown between − and +, e.g. "6–12". */
function savedRange(item: HTMLElement) {
  const [min, max] = within(within(item).getByRole("group", { name: /^Repeticiones/ })).getByRole("status").textContent!.split("–").map(Number);
  return { min, max };
}

const card = (name: string) => screen.getByRole("article", { name });

describe("RoutinesSection", () => {
  it("previews A and B with proposed slots and saves them", async () => {
    const { user, backend } = await setup();
    expect(screen.getByRole("status")).toHaveTextContent("Aún no tienes rutinas");
    expect(screen.getByText(/No exige que cada sesión sea de cuerpo completo/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Que las proponga la app" }));
    const preview = await screen.findByRole("region", { name: "Vista previa del plan" });
    expect(preview).toHaveTextContent("Remo a una mano con mancuerna");
    expect(within(preview).getAllByText("Propuesto").length).toBeGreaterThan(0);
    expect(preview).toHaveTextContent("Accesorio opcional: Opcional");
    expect(preview).toHaveTextContent("No usado");
    await user.click(within(preview).getByRole("button", { name: "Guardar plan" }));
    await waitFor(() => expect(card("Sesión A")).toBeInTheDocument());
    expect(backend.callsTo("apply_training_plan")[0]!.args).toEqual({ today: "2026-12-08" });
    const a = card("Sesión A");
    const names = [...a.querySelectorAll(".session-item .ex-name")].map((n) => n.textContent);
    expect(names.indexOf("Sentadilla trasera con barra")).toBeLessThan(names.indexOf("Curl femoral tumbado"));
    expect(within(card("Sesión B")).getByText("Propuesto")).toBeInTheDocument();
  });

  it("shows health notes (screening, minors) in the preview", async () => {
    const note = "Eres menor de 18 años: el plan usa valores generales de salud, sin cargas máximas.";
    const { user } = await setup({ previewNotes: [note] });
    await user.click(screen.getByRole("button", { name: "Que las proponga la app" }));
    const preview = await screen.findByRole("region", { name: "Vista previa del plan" });
    expect(within(preview).getByRole("list", { name: "Avisos de salud" })).toHaveTextContent(note);
  });

  it("says that failure is optional", async () => {
    const { user } = await setup({ withPlan: true });
    const a = card("Sesión A");
    await user.click(within(a).getAllByText("De dónde salen estos valores")[0]!);
    expect(within(a).getAllByText(/Llegar al fallo es opcional/)[0]).toBeInTheDocument();
  });

  it("numbers variants without stacking digits", () => {
    expect(nextVariantName("Workout A")).toBe("Workout A2");
    expect(nextVariantName("Workout A2")).toBe("Workout A3");
    expect(nextVariantName("Brazos 9")).toBe("Brazos 10");
  });

  it("regenerating warns that a new version is saved", async () => {
    const { user, plan } = await setup({ withPlan: true });
    await user.click(screen.getByRole("button", { name: "Rehacer A y B" }));
    const preview = await screen.findByRole("region", { name: "Vista previa del plan" });
    expect(preview).toHaveTextContent("Se guardará como versión nueva");
    await user.click(within(preview).getByRole("button", { name: "Guardar como versión nueva" }));
    await waitFor(() => expect(plan.state.routines[0]!.versions).toHaveLength(2));
  });

  it("shows the basis of each value, verified or heuristic", async () => {
    const { user } = await setup({ withPlan: true });
    const a = card("Sesión A");
    await user.click(within(a).getAllByText("De dónde salen estos valores")[0]!);
    expect(within(a).getAllByText("Verificado")[0]).toBeInTheDocument();
    expect(within(a).getAllByText(/Heurística de práctica profesional/)[0]).toBeInTheDocument();
  });

  it("creates a routine by tapping exercises, without typing anything", async () => {
    const { user, backend } = await setup();
    const { layer, form, tap } = await build(user);
    expect(within(form).getByRole("button", { name: "Añade un ejercicio" })).toBeDisabled();
    for (const name of ["Press de banca con barra", "Salto al cajón", "Curl con barra", "Estiramiento de gemelo en la pared"]) await tap(name);
    await within(form).findByRole("listitem", { name: "Estiramiento de gemelo en la pared" });
    await tap("Curl con barra");
    expect(within(form).queryByRole("listitem", { name: "Curl con barra" })).not.toBeInTheDocument();
    expect(within(layer).getByRole("button", { name: "Salto al cajón" })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(form).getByRole("button", { name: "Guardar rutina" }));
    expect(await screen.findByRole("article", { name: "Mi rutina 1" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.callsTo("create_routine")[0]!.args.input).toMatchObject({ name: "Mi rutina 1", copy_of: null, as_variant: false, target_duration_s: null });
    const [bench, jump, stretch] = savedItems(backend, "create_routine");
    expect(bench).toMatchObject({ exercise_id: "barbell-bench-press" });
    // Each kind keeps its own dose: a jump or a stretch does not get that of a lift.
    expect(jump).toMatchObject({ exercise_id: "box-jump", sets: 3, reps: { min: 4, max: 8 }, rir_target: null, load_intent: null });
    expect(stretch).toMatchObject({ exercise_id: "wall-calf-stretch", reps: null, duration_s: { min: 30, max: 30 }, rir_target: null });
  });

  it("changes sets, repetitions, seconds and order with buttons and saves a new version", async () => {
    const { user, plan, backend } = await setup({ withPlan: true });
    const { form, tap } = await build(user, "Sesión A");
    const bench = within(form).getByRole("listitem", { name: "Press de banca con barra" });
    const before = plan.state.routines[0]!.versions[0]!.items[0]!;
    await user.click(within(bench).getByRole("button", { name: /^Más series/ }));
    await user.click(within(bench).getByRole("button", { name: /^Más repeticiones/ }));
    const rir = within(bench).getByLabelText("RIR");
    await user.clear(rir);
    await user.type(rir, "1");
    await user.click(within(bench).getByRole("button", { name: "Bajar Press de banca con barra" }));
    await tap("Estiramiento de gemelo en la pared");
    const stretch = await within(form).findByRole("listitem", { name: "Estiramiento de gemelo en la pared" });
    await user.click(within(stretch).getByRole("button", { name: /^Más segundos/ }));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(plan.state.routines[0]!.versions).toHaveLength(2));
    const items = savedItems(backend);
    expect(items[1]).toMatchObject({ exercise_id: "barbell-bench-press", sets: before.sets + 1, reps: { min: before.reps!.min + 1, max: before.reps!.max + 1 }, rir_target: 1 });
    expect(items.at(-1)).toMatchObject({ duration_s: { min: 35, max: 35 } });
    // The stored name of A stays as it was even though it is shown in Spanish.
    expect(backend.callsTo("save_routine_version")[0]!.args.input).toMatchObject({ name: "Workout A" });
  });

  it("moves the whole range without crossing its limits", () => {
    expect(shiftRange({ min: 8, max: 12 }, 1, 50)).toEqual({ min: 9, max: 13 });
    expect(shiftRange({ min: 1, max: 5 }, -1, 50)).toEqual({ min: 1, max: 5 });
    expect(shiftRange({ min: 3, max: 8 }, -5, 600)).toEqual({ min: 1, max: 6 });
    expect(shiftRange({ min: 590, max: 598 }, 5, 600)).toEqual({ min: 592, max: 600 });
  });

  it("shows Rust validation errors and keeps the changes", async () => {
    const { user } = await setup({ withPlan: true });
    const { form } = await build(user, "Sesión A");
    await user.clear(within(form).getByLabelText("Nombre"));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(await within(form).findByRole("alert")).toBeInTheDocument();
    expect(within(form).getByLabelText("Nombre")).toHaveAttribute("aria-invalid", "true");
    expect(within(form).getByRole("listitem", { name: "Press de banca con barra" })).toBeInTheDocument();
  });

  it("asks before leaving with unsaved changes", async () => {
    const { user, backend } = await setup({ withPlan: true });
    const { layer, form } = await build(user, "Sesión A");
    await user.click(within(form).getByRole("button", { name: "Quitar Press de banca con barra" }));
    await user.click(within(layer).getByRole("button", { name: "Cerrar sin guardar" }));
    const ask = within(layer).getByRole("alertdialog", { name: "Cambios sin guardar" });
    expect(within(ask).getByRole("button", { name: "Seguir aquí" })).toHaveFocus();
    // Escape goes back to the routine instead of throwing it away.
    await user.keyboard("{Escape}");
    expect(within(layer).queryByRole("alertdialog")).not.toBeInTheDocument();
    await user.keyboard("{Escape}");
    await user.click(within(layer).getByRole("button", { name: "Salir sin guardar" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(backend.callsTo("save_routine_version")).toHaveLength(0);
  });

  it("changes an exercise for a compatible alternative, in the same place", async () => {
    const { user, backend } = await setup({ withPlan: true });
    const { form } = await build(user, "Sesión A");
    const swaps = within(form).getByRole("group", { name: "Cambiar Press de banca con barra por otro parecido" });
    await user.click(within(swaps).getByRole("button", { name: "Press de banca con mancuernas" }));
    await within(form).findByRole("listitem", { name: "Press de banca con mancuernas" });
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(backend.callsTo("save_routine_version")).toHaveLength(1));
    expect(savedItems(backend)[0]).toMatchObject({ exercise_id: "dumbbell-bench-press", slot: "horizontal-push" });
  });

  it("keeps the last valid number while a field is empty or out of its limits", async () => {
    const { user, backend } = await setup({ withPlan: true });
    const { form } = await build(user, "Sesión A");
    const bench = within(form).getByRole("listitem", { name: "Press de banca con barra" });
    const { min, max } = savedRange(bench);
    const field = within(bench).getByLabelText("Reps mín.");
    await user.clear(field);
    expect(savedRange(bench)).toEqual({ min, max });
    await user.type(field, "99");
    await user.tab();
    expect(field).toHaveValue(50);
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(savedItems(backend)[0]!.reps).toEqual({ min: 50, max }));
  });

  it("names the exercise at fault and opens its values", async () => {
    const { user } = await setup({ withPlan: true, saveError: { kind: "validation", field: "items.0.rir_target", message: "El RIR debe estar entre 0 y 10." } });
    const { form } = await build(user, "Sesión A");
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("Press de banca con barra: El RIR debe estar entre 0 y 10.");
    const bench = within(form).getByRole("listitem", { name: "Press de banca con barra" });
    expect(bench.querySelector("details")).toHaveAttribute("open");
    expect(within(bench).getByLabelText("RIR")).toHaveAttribute("aria-invalid", "true");
  });

  it("removes any routine from the list and can undo it", async () => {
    const { user } = await setup({ withPlan: true });
    await user.click(screen.getByRole("button", { name: "Quitar Sesión B" }));
    await waitFor(() => expect(screen.queryByRole("article", { name: "Sesión B" })).not.toBeInTheDocument());
    const notice = screen.getByText(/Has quitado Sesión B/);
    expect(notice).toHaveTextContent("vuelve a ponerla en sus días");
    expect(notice).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("article", { name: "Sesión B" })).toBeInTheDocument();
    expect(screen.queryByText(/Has quitado/)).not.toBeInTheDocument();
  });

  it("recovers a routine removed before the last one", async () => {
    const { user } = await setup({ withPlan: true });
    await user.click(screen.getByRole("button", { name: "Quitar Sesión A" }));
    await waitFor(() => expect(screen.queryByRole("article", { name: "Sesión A" })).not.toBeInTheDocument());
    await user.click(screen.getByRole("button", { name: "Quitar Sesión B" }));
    const gone = await screen.findByRole("list", { name: "Rutinas quitadas" });
    await waitFor(() => expect(within(gone).getAllByRole("listitem")).toHaveLength(2));
    await user.click(within(gone).getByRole("button", { name: "Recuperar Sesión A" }));
    expect(await screen.findByRole("article", { name: "Sesión A" })).toBeInTheDocument();
  });

  it("warns when the session is longer than the profile maximum", async () => {
    await setup({ withPlan: true, maxSessionS: 1800 });
    expect(within(card("Sesión A")).getByRole("note")).toHaveTextContent("No se recorta nada");
  });

  it("creates a variant and lists versions", async () => {
    const { user } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Crear variante" }));
    expect(await screen.findByRole("article", { name: "Sesión A2" })).toHaveTextContent("variante");
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Versiones" }));
    expect(await screen.findByRole("list", { name: "Historial de versiones" })).toHaveTextContent("Versión 1");
  });

  it("shows direct and indirect sets apart, the configurable factor and excluded muscles", async () => {
    const { user } = await setup({ withPlan: true });
    const vol = await screen.findByRole("region", { name: "Volumen semanal planificado" });
    await waitFor(() => expect(within(vol).getByRole("table")).toBeInTheDocument());
    const chest = within(vol).getByRole("row", { name: /Pecho/ });
    expect(within(chest).getAllByRole("cell")[0]).toHaveTextContent("3");
    expect(within(chest).getAllByRole("cell")[3]).toHaveTextContent("≥10/sem (ACSM 2026)");
    expect(vol).toHaveTextContent("no una equivalencia fisiológica");
    expect(within(vol).getByRole("region", { name: "No incluidos" })).toHaveTextContent("Tibial anterior");
    const factor = within(vol).getByLabelText("Factor de series indirectas (0–1)");
    await user.clear(factor);
    await user.type(factor, "0.25");
    await user.click(within(vol).getByRole("button", { name: "Aplicar factor" }));
    await waitFor(() => expect((within(vol).getByLabelText("Factor de series indirectas (0–1)") as HTMLInputElement).value).toBe("0.25"));
  });
});
