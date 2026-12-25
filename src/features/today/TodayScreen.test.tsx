import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { GOAL_CATALOG, lsitSummary } from "../../test/goalsFixtures";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, NEEDS_SETUP } from "../../test/foodFixtures";
import { LEARN_NEEDS_SETUP, mockLearnState } from "../../test/learnFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { ALL_RECS, view as recs } from "../../test/recommendations";
import { mockWorkoutState } from "../../test/workoutFixtures";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { detectedText } from "../recommendations/labels";
import { TodayScreen } from "./TodayScreen";

type Handlers = Record<string, (a: Record<string, unknown>) => unknown>;

function setup(o: { today?: string; withPlan?: boolean; active?: boolean; handlers?: Handlers; notes?: string[]; prepare?: (p: ReturnType<typeof mockPlanState>) => void } = {}) {
  const today = o.today ?? "2026-12-10";
  const plan = mockPlanState({ withPlan: o.withPlan ?? true, today: "2026-12-10", notes: o.notes });
  o.prepare?.(plan);
  const workout = mockWorkoutState({ active: o.active });
  const backend = mockBackend({ profile: PROFILE }, {
    ...workout.handlers,
    ...plan.handlers,
    list_goals: () => [lsitSummary(3)],
    get_goal_catalog: () => GOAL_CATALOG,
    get_recommendations: () => recs(ALL_RECS),
    ...o.handlers,
  });
  const on = { onStarted: vi.fn(), onContinue: vi.fn(), onOpenPlan: vi.fn(), onOpenGoals: vi.fn(), onOpenProgress: vi.fn(), onOpenAdvice: vi.fn(), onCook: vi.fn(), onStudy: vi.fn(), onOpenNutrition: vi.fn(), onSetUpFood: vi.fn(), onSetUpLearn: vi.fn(), onOpenCredits: vi.fn() };
  const active = o.active ? (workout.handlers.get_active_workout!({}) as WorkoutView) : null;
  render(<TodayScreen today={today} active={active} {...on} />);
  return { user: userEvent.setup(), backend, plan, on };
}
const title = () => screen.findByRole("heading", { level: 1 });

describe("TodayScreen", () => {
  it("shows today's session with its exercises drawn and starts it with one click", async () => {
    const { user, backend, plan, on } = setup();
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    const strip = await screen.findByRole("list", { name: "Ejercicios de la sesión" });
    await waitFor(() => expect(within(strip).getByText("Peso muerto rumano con barra")).toBeInTheDocument());
    expect(screen.getByText(/^\d+ ejercicios, unos \d+ minutos$/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Empezar" }));
    await waitFor(() => expect(on.onStarted).toHaveBeenCalled());
    const entry = plan.state.entries.find((e) => e.date === "2026-12-10")!;
    expect(backend.callsTo("start_workout")[0]!.args.input).toEqual({ type: "calendar_entry", entry_id: entry.id });
  });

  it("just installed, offers to start with Comida and Aprender too", async () => {
    const { user, on } = setup({ withPlan: false });
    expect(await title()).toHaveTextContent("Empieza por tu plan");
    const more = within(await screen.findByRole("region", { name: "Además de entrenar" }));
    await user.click(more.getByRole("button", { name: "Empezar con Comida" }));
    expect(on.onSetUpFood).toHaveBeenCalled();
    await user.click(more.getByRole("button", { name: "Empezar con Aprender" }));
    expect(on.onSetUpLearn).toHaveBeenCalled();
  });

  it("does not insist on the other modules once there is a workout, nor offers one already in use", async () => {
    setup({ handlers: { list_workout_history: () => ({ items: [], total: 1 }) } });
    await title();
    await screen.findByRole("region", { name: "Tu semana" });
    expect(screen.queryByRole("region", { name: "Además de entrenar" })).not.toBeInTheDocument();
    cleanup();
    setup({ handlers: mockLearnState().handlers });
    const more = within(await screen.findByRole("region", { name: "Además de entrenar" }));
    expect(more.getByRole("button", { name: "Empezar con Comida" })).toBeInTheDocument();
    expect(more.queryByRole("button", { name: "Empezar con Aprender" })).not.toBeInTheDocument();
  });

  describe("with data of the other apps on this computer", () => {
    const trained = { list_workout_history: () => ({ items: [], total: 9 }) };
    const adoptable = (food: boolean, learn: boolean) => {
      const [f, l] = [mockFoodState({ state: { ...NEEDS_SETUP, adoptable: food } }), mockLearnState({ state: { ...LEARN_NEEDS_SETUP, adoptable: learn } })];
      return { ...trained, ...f.handlers, ...l.handlers };
    };

    it("offers them right after the session, also to who already trains, and brings both at once", async () => {
      const { user, backend } = setup({ handlers: adoptable(true, true) });
      const band = await screen.findByRole("region", { name: "Datos de Food OS y Learn OS" });
      await user.click(within(band).getByRole("button", { name: "Traer mis datos" }));
      expect(await screen.findByText("Ya tienes aquí tus datos de Food OS y Learn OS.")).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Traer mis datos" })).not.toBeInTheDocument();
      expect(await screen.findByRole("region", { name: "Lo que has comido" })).toBeInTheDocument();
      expect(await title()).toHaveFocus();
      expect(backend.callsTo("adopt_food_data")).toHaveLength(1);
      expect(backend.callsTo("learn_adopt_data")).toHaveLength(1);
    });

    it("one that is damaged does not keep the other out", async () => {
      const damaged = { learn_adopt_data: () => { throw { kind: "validation", field: null, message: "El fichero está dañado." }; } };
      const { user } = setup({ handlers: { ...adoptable(true, true), ...damaged } });
      await user.click(await screen.findByRole("button", { name: "Traer mis datos" }));
      expect(await screen.findByText("Ya tienes aquí tus datos de Food OS.")).toBeInTheDocument();
      const left = await screen.findByRole("region", { name: "Datos de Learn OS" });
      expect(within(left).getByRole("alert")).toHaveTextContent("Learn OS: El fichero está dañado.");
      expect(within(left).getByRole("button", { name: "Traer mis datos" })).toBeEnabled();
    });

    it("says nothing when there is nothing to bring", async () => {
      setup({ handlers: adoptable(false, false) });
      await screen.findByRole("region", { name: "Tu semana" });
      expect(screen.queryByRole("button", { name: "Traer mis datos" })).not.toBeInTheDocument();
    });
  });

  it("shows the clip of the session in the big picture", async () => {
    setup();
    // The first exercise of session B has no clip; the second one does.
    expect(await screen.findByLabelText("Vídeo: Press militar con barra")).toBeInTheDocument();
  });

  it("shows the health note of the plan until the first workout is done", async () => {
    const note = "Eres menor de 18 años: el plan usa valores generales de salud.";
    const { user, backend } = setup({ withPlan: false, notes: [note] });
    await user.click(await screen.findByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(backend.callsTo("apply_training_plan")).toHaveLength(1));
    expect(await screen.findByRole("complementary", { name: "Antes de empezar" })).toHaveTextContent(note);
  });

  it("does not repeat the health note once there are workouts", async () => {
    const { backend } = setup({ notes: ["Consulta a un profesional."], handlers: { list_workout_history: () => ({ items: [], total: 3 }) } });
    await title();
    await waitFor(() => expect(backend.callsTo("list_workout_history")).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole("complementary", { name: "Antes de empezar" })).not.toBeInTheDocument());
  });

  it("on a free day says when the next one is and can bring it forward", async () => {
    const { user, plan, on } = setup({ today: "2026-12-08" });
    expect(await title()).toHaveTextContent("Hoy descansas");
    expect(screen.getByText(/La próxima es la sesión B, el jueves 10/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Hacerla hoy" }));
    await waitFor(() => expect(on.onStarted).toHaveBeenCalled());
    expect(plan.state.entries.find((e) => e.title === "Workout B")).toMatchObject({ date: "2026-12-08", moved_manually: true });
  });

  it("shows the exercises changed for today only", async () => {
    setup({
      prepare: (p) => {
        const entry = p.state.entries.find((e) => e.date === "2026-12-10")!;
        p.state.changed.set(entry.id, p.state.routines[0]!.versions[0]!.items.slice(0, 2));
      },
    });
    expect(await screen.findByText(/^2 ejercicios, unos \d+ minutos$/)).toBeInTheDocument();
    const strip = screen.getByRole("list", { name: "Ejercicios de la sesión" });
    await waitFor(() => expect(within(strip).getByText("Press de banca con barra")).toBeInTheDocument());
    expect(within(strip).getAllByRole("listitem")).toHaveLength(2);
  });

  it("on a padel day names it, draws it and says when the next session is", async () => {
    setup({
      today: "2026-12-08",
      prepare: (p) => p.handlers.add_calendar_entry!({ entry: { date: "2026-12-08", kind: "sport", routine_id: null, title: "Pádel", planned_duration_s: 5400, note: null } }),
    });
    expect(await title()).toHaveTextContent("Hoy, Pádel");
    expect(screen.getByText(/La próxima es la sesión B/)).toBeInTheDocument();
    expect(await within(screen.getByRole("region", { name: "Sesión de hoy" })).findByRole("img", { name: /Split step|Ilustración/ })).toBeInTheDocument();
  });

  it("continues an open workout", async () => {
    const { user, on } = setup({ active: true });
    expect(await title()).toHaveTextContent("Sigue con la sesión A");
    expect(screen.getByText("Llevas 0 de 4 series.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Empezar" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Continuar" }));
    expect(on.onContinue).toHaveBeenCalled();
  });

  it("without sessions creates the plan in one click", async () => {
    const { user, backend } = setup({ withPlan: false });
    expect(await title()).toHaveTextContent("Empieza por tu plan");
    expect(await within(screen.getByRole("region", { name: "Sesión de hoy" })).findByLabelText(/^Vídeo: /)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(backend.callsTo("apply_training_plan")).toHaveLength(1));
    await waitFor(async () => expect(await title()).not.toHaveTextContent("Empieza por tu plan"));
  });

  it("marks the session as done and says when the next one is", async () => {
    setup({ prepare: (p) => (p.state.entries.find((e) => e.date === "2026-12-10")!.status = "completed") });
    expect(await title()).toHaveTextContent("Sesión B, hecha");
    expect(screen.getByText(/La próxima es la sesión/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Empezar" })).not.toBeInTheDocument();
  });

  it("passes today's session to tomorrow", async () => {
    const { user, plan } = setup();
    await title();
    await user.click(screen.getByRole("button", { name: "Hoy no puedo" }));
    await user.click(screen.getByRole("button", { name: "Pasarla a mañana" }));
    await waitFor(() => expect(plan.state.entries.find((e) => e.title === "Workout B")!.date).toBe("2026-12-11"));
    await waitFor(async () => expect(await title()).toHaveTextContent("Hoy descansas"));
  });

  it("shows the week, the main goal and only one piece of advice", async () => {
    const { user, on } = setup();
    const week = await screen.findByRole("region", { name: "Tu semana" });
    expect(week).toHaveTextContent("0 de 2 sesiones");
    const goal = await screen.findByRole("region", { name: "Tu objetivo" });
    expect(goal).toHaveTextContent("Fase 4 de 6");
    const advice = await screen.findByRole("region", { name: "Consejo" });
    // The first one of the list, which Rust sorts by priority.
    expect(advice).toHaveTextContent(detectedText(ALL_RECS[0]!, "kg"));
    expect(advice).toHaveTextContent("No es un diagnóstico médico.");
    await user.click(within(advice).getByRole("button", { name: `Ver los ${ALL_RECS.length} consejos` }));
    expect(on.onOpenAdvice).toHaveBeenCalled();
    await user.click(within(goal).getByRole("button", { name: "Ver el camino" }));
    expect(on.onOpenGoals).toHaveBeenCalledWith(lsitSummary(3).goal.id);
  });

  it("keeps the session available when goals and advice cannot be read", async () => {
    const fail = () => {
      throw { kind: "unavailable", field: null, message: "No disponible." };
    };
    setup({ handlers: { list_goals: fail, get_goal_catalog: fail, get_recommendations: fail } });
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect(screen.getByRole("button", { name: "Empezar" })).toBeEnabled();
    expect(screen.queryByRole("region", { name: "Tu objetivo" })).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Consejo" })).not.toBeInTheDocument();
  });

  it("opens the sheet of an exercise full screen", async () => {
    const { user } = setup();
    const strip = await screen.findByRole("list", { name: "Ejercicios de la sesión" });
    await user.click(await within(strip).findByRole("button", { name: /Plancha frontal/ }));
    const layer = await screen.findByRole("dialog", { name: /Plancha frontal/ });
    expect(await within(layer).findByRole("heading", { name: "Cómo se hace" })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
