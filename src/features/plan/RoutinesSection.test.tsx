import type { RoutineItem } from "../../ipc/bindings/RoutineItem";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { CATALOG, PROFILE, mockBackend } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { nextVariantName, RoutinesSection } from "./RoutinesSection";

async function setup(opts: Parameters<typeof mockPlanState>[0] = {}) {
  const user = userEvent.setup();
  const plan = mockPlanState(opts);
  const backend = mockBackend({ profile: PROFILE }, plan.handlers);
  render(<RoutinesSection catalog={CATALOG} today="2026-12-08" />);
  await screen.findByRole("heading", { name: "Tus sesiones" });
  return { user, plan, backend };
}

const card = (name: string) => screen.getByRole("article", { name });

describe("RoutinesSection", () => {
  it("previews A and B with proposed slots and saves them", async () => {
    const { user, backend } = await setup();
    expect(screen.getByRole("status")).toHaveTextContent("Aún no tienes sesiones");
    expect(screen.getByText(/No exige que cada sesión sea de cuerpo completo/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Crear mis sesiones" }));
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
    await user.click(screen.getByRole("button", { name: "Crear mis sesiones" }));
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
    await user.click(screen.getByRole("button", { name: "Volver a crearlas" }));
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

  it("edits sets, RIR and order and saves a new version", async () => {
    const { user, plan, backend } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Editar" }));
    const form = screen.getByRole("form", { name: "Editar Workout A" });
    const bench = within(form).getByRole("listitem", { name: "Press de banca con barra" });
    const sets = within(bench).getByLabelText("Series");
    await user.clear(sets);
    await user.type(sets, "4");
    const rir = within(bench).getByLabelText("RIR");
    await user.clear(rir);
    await user.type(rir, "1");
    await user.click(within(form).getByRole("button", { name: "Bajar Press de banca con barra" }));
    await user.click(within(form).getByRole("button", { name: "Guardar versión nueva" }));
    await waitFor(() => expect(plan.state.routines[0]!.versions).toHaveLength(2));
    const saved = backend.callsTo("save_routine_version")[0]!.args.input as { items: { exercise_id: string; sets: number; rir_target: number }[] };
    expect(saved.items[1]).toMatchObject({ exercise_id: "barbell-bench-press", sets: 4, rir_target: 1 });
  });

  it("shows Rust validation errors and keeps the form", async () => {
    const { user } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Editar" }));
    const form = screen.getByRole("form", { name: "Editar Workout A" });
    await user.clear(within(form).getAllByLabelText("Series")[0]!);
    await user.click(within(form).getByRole("button", { name: "Guardar versión nueva" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("Las series deben estar entre 1 y 10");
  });

  it("changes an exercise for a compatible alternative", async () => {
    const { user, backend } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Editar" }));
    const form = screen.getByRole("form", { name: "Editar Workout A" });
    await user.selectOptions(within(form).getByLabelText("Ejercicio 1"), "dumbbell-bench-press");
    await user.click(within(form).getByRole("button", { name: "Guardar versión nueva" }));
    await waitFor(() => expect(backend.callsTo("save_routine_version")).toHaveLength(1));
    const saved = backend.callsTo("save_routine_version")[0]!.args.input as { items: { exercise_id: string }[] };
    expect(saved.items[0]!.exercise_id).toBe("dumbbell-bench-press");
  });

  it("adds a jump and a stretch with the dose of their kind, not with that of a lift", async () => {
    const { user, backend } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Editar" }));
    const form = screen.getByRole("form", { name: "Editar Workout A" });
    for (const [id, name] of [["box-jump", "Salto al cajón"], ["wall-calf-stretch", "Estiramiento de gemelo en la pared"]] as const) {
      await user.selectOptions(within(form).getByLabelText("Añadir ejercicio"), id);
      await user.click(within(form).getByRole("button", { name: "Añadir" }));
      expect(await within(form).findByRole("listitem", { name })).toBeInTheDocument();
    }
    await user.click(within(form).getByRole("button", { name: "Guardar versión nueva" }));
    await waitFor(() => expect(backend.callsTo("save_routine_version")).toHaveLength(1));
    const { items } = backend.callsTo("save_routine_version")[0]!.args.input as { items: RoutineItem[] };
    expect(items.at(-2)).toMatchObject({ exercise_id: "box-jump", sets: 3, reps: { min: 4, max: 8 }, rir_target: null, load_intent: null });
    expect(items.at(-1)).toMatchObject({ exercise_id: "wall-calf-stretch", reps: null, duration_s: { min: 30, max: 30 }, rir_target: null });
  });

  it("warns when the session is longer than the profile maximum", async () => {
    await setup({ withPlan: true, maxSessionS: 1800 });
    expect(within(card("Sesión A")).getByRole("note")).toHaveTextContent("No se recorta nada");
  });

  it("creates a variant and an extra routine and lists versions", async () => {
    const { user } = await setup({ withPlan: true });
    await user.click(within(card("Sesión A")).getByRole("button", { name: "Crear variante" }));
    expect(await screen.findByRole("article", { name: "Sesión A2" })).toHaveTextContent("variante");
    const form = screen.getByRole("group", { name: "Nueva sesión" });
    await user.type(within(form).getByLabelText("Nombre"), "Brazos");
    await user.selectOptions(within(form).getByLabelText("Primer ejercicio"), "barbell-curl");
    await user.click(within(form).getByRole("button", { name: "Crear sesión" }));
    expect(await screen.findByRole("article", { name: "Brazos" })).toBeInTheDocument();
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
