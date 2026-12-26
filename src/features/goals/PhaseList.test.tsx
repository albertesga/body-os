import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { EXERCISES, mockBackend } from "../../test/fixtures";
import { GOAL_CATALOG, lsitDetail, lsitPhases, lsitSummary, sprintDetail, sprintSummary } from "../../test/goalsFixtures";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { GoalsScreen } from "./GoalsScreen";

const TODAY = "2026-12-10";
const EMPTY_LIBRARY = { catalog_version: 1, sources: {}, exercises: [], favorites: [], selection: [], coverage: [], prescriptions: [], flexibility_doses: [], primary_goal: null };

function setup(extra: Record<string, (a: Record<string, unknown>) => unknown> = {}, onWorkoutStarted?: (w: WorkoutView) => void) {
  const user = userEvent.setup();
  const backend = mockBackend(
    {},
    {
      get_goal_catalog: () => GOAL_CATALOG,
      list_goals: () => [lsitSummary(3), sprintSummary()],
      get_goal: (a) => (a.goalId === 2 ? sprintDetail() : lsitDetail(3)),
      get_exercise_library: () => EMPTY_LIBRARY,
      ...extra,
    },
  );
  render(<GoalsScreen today={TODAY} onWorkoutStarted={onWorkoutStarted} onRecordResult={() => undefined} />);
  return { user, backend };
}

async function openLsit(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("button", { name: "Abrir L-sit" }));
  return screen.findByRole("article", { name: "L-sit" });
}

const phaseItems = (root: HTMLElement) =>
  within(root)
    .getAllByRole("listitem")
    .filter((li) => li.classList.contains("phase"));

describe("Goal phases", () => {
  it("lists phase k of n on the goal card", async () => {
    setup();
    const card = await screen.findByRole("button", { name: "Abrir L-sit" });
    expect(card).toHaveTextContent("Fase 4 de 6 · quedan 3 fases");
  });

  it("shows the plan of the current phase: dose, cues, basis and support exercises", async () => {
    const { user } = setup();
    const art = await openLsit(user);
    expect(within(art).getByText("Cuánto falta").nextSibling).toHaveTextContent("Fase 4 de 6 · quedan 3 fases");
    expect(within(art).getByText("Estimación").nextSibling).toHaveTextContent("Aún no hay datos para estimar");
    const current = phaseItems(art)[3]!;
    const practice = within(current).getByRole("region", { name: "Práctica de la fase 4" });
    const dose = GOAL_CATALOG.skills.find((s) => s.id === "l-sit")!.stages[3]!.plan.practice.dose;
    expect(practice).toHaveTextContent(`${dose.sets.min}–${dose.sets.max} series × ${dose.seconds!.min}–${dose.seconds!.max} s`);
    expect(practice).toHaveTextContent(`descanso ${dose.rest_s} s`);
    expect(practice).toHaveTextContent("Pauta orientativa, sin referencia verificada");
    expect(within(practice).getAllByRole("listitem").length).toBeGreaterThanOrEqual(2);
    const support = within(current).getByRole("region", { name: "Ejercicios de apoyo de la fase 4" });
    expect(support).toHaveTextContent("Elevación de rodillas colgado");
    expect(support).toHaveTextContent("RIR 3");
    expect(within(support).getAllByText("Base de la pauta").length).toBeGreaterThan(0);
    expect(within(current).getByRole("note")).toHaveTextContent(/Si persiste, consulta a un profesional sanitario/);
  });

  it("says what is left in the current phase", async () => {
    const d = lsitDetail(4);
    d.phases = lsitPhases(4, 6);
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    const current = phaseItems(art)[4]!;
    expect(current).toHaveTextContent("Mejor 6 s de 10 s · faltan 4 s (60 %)");
    expect(phaseItems(art)[5]).toHaveTextContent("Aún sin marca · objetivo 20 s");
  });

  it("shows the pace estimate and warns when it falls after the due date", async () => {
    const d = lsitDetail(3);
    d.summary.remaining = { ...d.summary.remaining, estimate: { status: "estimated", days_per_phase: 30, days_left: 90, weeks_left: 13, after_due: true } };
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    const est = within(art).getByText("Estimación").nextSibling as HTMLElement;
    expect(est).toHaveTextContent("Unas 13 semanas");
    expect(est).toHaveTextContent("no es una promesa");
    expect(est).toHaveTextContent("A este ritmo llegarías después de tu fecha objetivo.");
  });

  it("edits the plan of a phase and goes back to the app's plan", async () => {
    const { user, backend } = setup({ set_goal_phase_plan: () => lsitDetail(3), reset_goal_phase_plan: () => lsitDetail(3) });
    const art = await openLsit(user);
    const current = phaseItems(art)[3]!;
    await user.click(within(current).getByRole("button", { name: "Editar plan" }));
    const sets = within(current).getByLabelText("Series mín. (práctica)");
    await user.clear(sets);
    await user.type(sets, "4");
    await user.click(within(current).getByRole("button", { name: "Guardar plan" }));
    await waitFor(() => expect(backend.callsTo("set_goal_phase_plan")).toHaveLength(1));
    const args = backend.callsTo("set_goal_phase_plan")[0]!.args as { goalId: number; phase: unknown; items: { role: string; dose: { sets: { min: number } } }[] };
    expect(args.goalId).toBe(1);
    expect(args.phase).toEqual({ type: "stage", stage_id: 103 });
    expect(args.items[0]).toMatchObject({ role: "practice", dose: { sets: { min: 4 } } });
    expect(args.items.filter((i) => i.role === "support")).toHaveLength(lsitDetail(3).phases[3]!.support.length);

    await user.click(within(phaseItems(art)[3]!).getByRole("button", { name: "Volver a la pauta de la app" }));
    await waitFor(() => expect(backend.callsTo("reset_goal_phase_plan")[0]!.args).toMatchObject({ goalId: 1, phase: { type: "stage", stage_id: 103 } }));
  });

  it("rejects a dose that is not a whole number before calling Rust", async () => {
    const { user, backend } = setup();
    const art = await openLsit(user);
    const current = phaseItems(art)[3]!;
    await user.click(within(current).getByRole("button", { name: "Editar plan" }));
    const sets = within(current).getByLabelText("Series mín. (práctica)");
    await user.clear(sets);
    await user.type(sets, "dos");
    await user.click(within(current).getByRole("button", { name: "Guardar plan" }));
    expect(within(current).getByRole("alert")).toHaveTextContent("Escribe números enteros");
    expect(backend.callsTo("set_goal_phase_plan")).toHaveLength(0);
  });

  it("starts a workout with the phase's support exercises", async () => {
    const started = vi.fn();
    const view = { session: { id: 9, title: "L-sit", exercises: [] } } as unknown as WorkoutView;
    const { user, backend } = setup({ start_workout: () => view }, started);
    const art = await openLsit(user);
    // The current phase, from the top or from the phase itself: the same workout.
    await user.click(within(phaseItems(art)[3]!).getByRole("button", { name: "Entrenar esta fase" }));
    await waitFor(() => expect(started).toHaveBeenCalledWith(view));
    await user.click(within(art).getByRole("button", { name: "Entrenar la fase 4" }));
    await waitFor(() => expect(started).toHaveBeenCalledTimes(2));
    for (const call of backend.callsTo("start_workout")) expect(call.args).toMatchObject({ input: { type: "goal_phase", goal_id: 1, phase: { type: "stage", stage_id: 103 } }, today: TODAY });
  });

  it("highlights training, leaves the attempt second and editing in 'Más opciones'", async () => {
    const { user } = setup();
    const art = await openLsit(user);
    const current = phaseItems(art)[3]!;
    expect(art.querySelectorAll(".btn-primary, .btn-on")).toHaveLength(1);
    expect(within(art).getByRole("button", { name: "Entrenar la fase 4" })).toHaveClass("btn-on");
    const train = within(current).getByRole("button", { name: "Entrenar esta fase" });
    expect(train.nextElementSibling).toBe(within(current).getByRole("button", { name: "Registrar intento de esta fase" }));
    const edit = within(current).getByRole("button", { name: "Editar plan" });
    expect(edit).not.toBeVisible();
    await user.click(within(current).getByText("Más opciones"));
    expect(edit).toBeVisible();
    expect(phaseItems(art)[4]).toHaveTextContent("Pendiente");
  });

  it("highlights the result of a performance goal only when its phase has nothing to train", async () => {
    const d = sprintDetail();
    const { user } = setup({ get_goal: () => d });
    await user.click(await screen.findByRole("button", { name: /Abrir 10 m/ }));
    expect(await screen.findByRole("button", { name: "Registrar resultado" })).toHaveClass("btn-primary");
    await user.click(screen.getByRole("button", { name: "‹ Objetivos" }));
    d.phases[1]!.can_train = true;
    await user.click(await screen.findByRole("button", { name: /Abrir 10 m/ }));
    expect(await screen.findByRole("button", { name: "Entrenar la fase 2" })).toHaveClass("btn-on");
    expect(screen.getByRole("button", { name: "Registrar resultado" })).not.toHaveClass("btn-primary");
  });

  it("opens the sheet of a support exercise to see its technique", async () => {
    const { user } = setup({ get_exercise_library: () => ({ ...EMPTY_LIBRARY, sources: EXERCISES.sources, exercises: EXERCISES.exercises }) });
    const art = await openLsit(user);
    const support = within(phaseItems(art)[3]!).getByRole("region", { name: "Ejercicios de apoyo de la fase 4" });
    await user.click((await within(support).findAllByRole("button", { name: /^Ver la técnica de .* en su ficha$/ }))[0]!);
    expect(await screen.findByRole("dialog", { name: /^Ficha: / })).toBeInTheDocument();
  });

  it("opens the attempt form on the phase's stage", async () => {
    const { user } = setup();
    const art = await openLsit(user);
    await user.click(within(phaseItems(art)[3]!).getByRole("button", { name: "Registrar intento de esta fase" }));
    const form = screen.getByRole("form", { name: "Registrar intento" });
    expect(within(form).getByLabelText("Etapa")).toHaveValue("103");
    expect(form).toContainElement(document.activeElement as HTMLElement);
  });

  it("shows numeric goals as stretches between milestones with what is left", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("button", { name: /Abrir 10 m/ }));
    const art = await screen.findByRole("article", { name: "10 m en 1,80 s" });
    const phases = within(art).getByRole("region", { name: "Fases" });
    const items = phaseItems(phases);
    expect(items).toHaveLength(3);
    expect(items[1]).toHaveTextContent("Fase 2: 1,9 s → 1,85 s");
    expect(items[1]).toHaveTextContent("Faltan 0,01 s (80 %)");
    expect(within(items[1]!).getByText("Sin plan para esta fase. Añade una práctica o ejercicios de apoyo.")).toBeInTheDocument();
    expect(within(art).getByText("Cuánto falta").nextSibling).toHaveTextContent("Faltan 0,06 s");
  });

  it("shows the stop guideline in the plan of a demanding skill", async () => {
    const d = lsitDetail(3, { demanding: true });
    d.stop_text = "Detén el intento ante dolor, mareo o cualquier síntoma inusual. Si persisten, consulta a un profesional sanitario.";
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    expect(within(phaseItems(art)[3]!).getByRole("note")).toHaveTextContent(/Detén el intento.*profesional sanitario.*sin referencia verificada/);
  });

  it("hides 'Entrenar esta fase' without support exercises and shows reps criteria", async () => {
    const d = lsitDetail(3);
    d.phases = lsitPhases(3).map((v, i) =>
      i === 3 ? { ...v, support: [], can_train: false, phase: { ...v.phase, criterion: { kind: "reps", value: 5 } } } : v,
    );
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    const current = phaseItems(art)[3]!;
    expect(within(current).queryByRole("button", { name: "Entrenar esta fase" })).not.toBeInTheDocument();
    expect(current).toHaveTextContent("Aún sin marca · objetivo 5 reps");
    expect(within(art).getByText("Progreso").nextSibling).toHaveTextContent("50 %");
  });

  it("opens the new current phase after marking a stage", async () => {
    const { user } = setup({ set_stage_reached: () => lsitDetail(4) });
    const art = await openLsit(user);
    await user.click(within(phaseItems(art)[3]!).getByRole("button", { name: "Marcar como lograda L-sit completo" }));
    await waitFor(() => expect(within(phaseItems(art)[4]!).getByRole("button", { name: /Fase 5/ })).toHaveAttribute("aria-expanded", "true"));
    expect(within(phaseItems(art)[3]!).getByRole("button", { name: /Fase 4/ })).toHaveAttribute("aria-expanded", "false");
  });

  it("a closed goal shows its phases without editing", async () => {
    const d: GoalDetail = lsitDetail(3);
    d.summary = { ...d.summary, goal: { ...d.summary.goal, status: "completed", completed_at: "2026-12-10T12:00:00Z" } };
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    expect(within(art).queryByRole("button", { name: "Editar plan" })).not.toBeInTheDocument();
    expect(within(art).queryByRole("button", { name: "Entrenar esta fase" })).not.toBeInTheDocument();
  });
});
