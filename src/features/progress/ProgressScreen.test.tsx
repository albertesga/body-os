import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import type { ExerciseMark } from "../../ipc/bindings/ExerciseMark";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import { card, dashboard, regions } from "../../test/dashboardFixtures";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockMarks } from "../../test/marksFixtures";
import { SIDES, STAGNATION, view } from "../../test/recommendations";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { lifts, ProgressScreen, trendSentence, type Lift } from "./ProgressScreen";

const noLifts = (): DashboardView => {
  const d = dashboard();
  return { ...d, dimensions: d.dimensions.map((x) => ({ ...x, subdimensions: x.subdimensions.map((s) => ({ ...s, cards: s.cards.filter((c) => c.source !== "training") })) })) };
};

function setup(o: { workouts?: boolean; marks?: ExerciseMark[]; complete?: boolean; data?: DashboardView; advice?: RuleRecommendation[] } = {}) {
  const w = mockWorkoutState();
  if (o.workouts ?? true) {
    w.handlers.start_workout!({ input: { type: "routine", routine_id: 1 } });
    if (o.complete)
      for (const x of w.state.session!.exercises.flatMap((e) => e.sets))
        w.handlers.complete_workout_set!({ setId: x.id, input: { load: null, unit: "kg", reps: 8, duration_s: null, rir: null, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false } });
    w.handlers.finish_workout!({ confirmed: true });
  }
  mockBackend({ profile: PROFILE }, { ...w.handlers, ...((o.workouts ?? true) ? {} : mockMarks({ marks: o.marks }).handlers), get_dashboard: () => o.data ?? dashboard(), get_recommendations: () => view(o.advice ?? []) });
  const on = { onOpen: vi.fn(), onOpenLibrary: vi.fn(), onNavigate: vi.fn(), onStartTraining: vi.fn() };
  render(<ProgressScreen today="2026-12-10" route={{ screen: "progress", view: "summary" }} {...on} />);
  return { user: userEvent.setup(), on };
}

describe("ProgressScreen", () => {
  it("says in plain words what goes up and draws the chosen exercise", async () => {
    const { user, on } = setup({ complete: true });
    expect(await screen.findByText("Sube Press de banca con barra.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /Press de banca con barra.*Mayor peso.*65 kg × 7.*Empezaste con 60 kg × 8/ })).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByText("≈ 80 kg")).toBeInTheDocument();
    expect(await screen.findByRole("img", { name: /Gráfico de progreso/ })).toBeInTheDocument();
    const recent = await screen.findByRole("region", { name: "Últimos entrenamientos" });
    await waitFor(() => expect(recent.querySelector('.tile[data-zone="push"] .art-frame')).toBeInTheDocument());
    expect(screen.queryByRole("region", { name: "Un consejo para ti" })).not.toBeInTheDocument();
    await user.click(within(recent).getByRole("button", { name: /^Sesión A/ }));
    expect(on.onOpen).toHaveBeenCalledWith("history", expect.any(Number));
  });

  it("offers the chart of exercises without external load, without inventing a trend", async () => {
    const { user } = setup({ data: noLifts(), complete: true });
    const tile = await within(await screen.findByRole("group", { name: "Elige un ejercicio" })).findByRole("button", { name: /Dominada prona/ });
    expect(screen.getByText("Elige un ejercicio para ver cómo cambia.")).toBeInTheDocument();
    expect(tile).toHaveTextContent("Más repeticiones9 reps");
    expect(tile).not.toHaveTextContent("1RM");
    await user.click(tile);
    expect(tile).toHaveAttribute("aria-pressed", "true");
    expect(await screen.findByRole("img", { name: /Gráfico de progreso/ })).toBeInTheDocument();
  });

  it("paints what has been trained and names what was chosen and is still waiting", async () => {
    const { user, on } = setup({
      data: { ...dashboard(), regions: regions({ "pectoralis-major-clavicular": { activity: "trained" }, quadriceps: { activity: "selected-untrained" } }).map((r) => (["pectoralis-major-clavicular", "quadriceps"].includes(r.region_id) ? r : { ...r, activity: "unselected" as const })) },
    });
    const body = await screen.findByRole("region", { name: "Tu cuerpo" });
    expect(within(body).getByRole("button", { name: /^Abrir el mapa de mi cuerpo\. En color: pectoral/ })).toBeInTheDocument();
    expect([...body.querySelectorAll("[data-zone]")].map((x) => x.getAttribute("data-zone"))).toEqual(["push"]);
    expect(within(body).getByText("Elegidos, sin ejercicios que los trabajen como principales en estos 3 meses: cuádriceps.")).toBeInTheDocument();
    expect(body).not.toHaveTextContent(/%|\d+ de \d+/);
    await user.click(within(body).getByRole("button"));
    expect(on.onOpen).toHaveBeenLastCalledWith("body");
  });

  it("shows the first advice with its drawing, and nothing when there is none", async () => {
    const { user, on } = setup({ advice: [STAGNATION] });
    const advice = await screen.findByRole("region", { name: "Un consejo para ti" });
    expect(advice).toHaveTextContent("Press de banca con barra: 3 semanas sin mejorar tu marca");
    expect(advice.querySelector('[data-zone="push"] .art-frame')).toBeInTheDocument();
    expect(advice).toHaveTextContent("No es un diagnóstico médico. No se ha cambiado nada de tu plan.");
    await user.click(within(advice).getByRole("button"));
    expect(on.onOpen).toHaveBeenLastCalledWith("recommendations");
  });

  it("keeps the referral of an advice about sides in plain sight", async () => {
    setup({ advice: [SIDES] });
    expect(await screen.findByRole("region", { name: "Un consejo para ti" })).toHaveTextContent(/si hay dolor o molestias, consulta a un profesional sanitario/);
  });

  it("without data draws no chart and says when it will appear", async () => {
    const { user, on } = setup({ workouts: false, data: noLifts() });
    expect(await screen.findByText(/Empieza por una marca que ya tengas/)).toBeInTheDocument();
    expect(screen.queryByRole("img", { name: /Gráfico/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ir a la sesión de hoy" }));
    expect(on.onStartTraining).toHaveBeenCalled();
  });

  it("writes the first mark down without any workout and shows it chosen", async () => {
    const { user } = setup({ workouts: false, data: noLifts() });
    await user.click(await screen.findByRole("button", { name: "Apuntar una marca" }));
    await user.type(await screen.findByRole("searchbox", { name: "Buscar ejercicio" }), "sentadilla trasera");
    await user.click(await screen.findByRole("button", { name: "Sentadilla trasera con barra" }));
    await user.type(await screen.findByLabelText("kg"), "100");
    await user.type(screen.getByLabelText("repeticiones"), "3");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    const tile = await screen.findByRole("button", { name: /Sentadilla trasera con barra.*Mayor peso.*100 kg × 3/ });
    expect(tile).toHaveAttribute("aria-pressed", "true");
    expect(tile).not.toHaveTextContent("Empezaste");
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(await screen.findByText("Con 3 registros o más se empieza a ver si subes.")).toBeInTheDocument();
  });

  it("chooses the exercise just marked among those already there", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("button", { name: "Apuntar marca" }));
    await user.type(await screen.findByRole("searchbox", { name: "Buscar ejercicio" }), "plancha frontal");
    await user.click(await screen.findByRole("button", { name: "Plancha frontal" }));
    await user.type(await screen.findByLabelText("segundos"), "75");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    expect(await screen.findByRole("heading", { name: "Evolución de Plancha frontal" })).toBeInTheDocument();
    expect(within(screen.getByRole("group", { name: "Elige un ejercicio" })).getAllByRole("button")).toHaveLength(3);
  });

  const byHand = (id: number, on: string, load_kg: number) => ({
    id, exercise_id: "barbell-back-squat", performed_at: `${on}T11:00:00Z`, performed_on: on, load_kg, reps: 5, duration_s: null, rir: null,
  });

  it("offers to undo the last mark of an exercise, even the only one there was", async () => {
    const { user } = setup({ workouts: false, data: noLifts(), marks: [byHand(1, "2026-12-08", 100)] });
    await user.click(await screen.findByRole("button", { name: /^Quitar 100 kg × 5/ }));
    const notice = await screen.findByText(/Has quitado 100 kg × 5/);
    expect(await screen.findByText(/Empieza por una marca que ya tengas/)).toBeInTheDocument();
    expect(notice).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("button", { name: /Sentadilla trasera con barra.*100 kg × 5/ })).toBeInTheDocument();
    expect(screen.queryByText(/Has quitado/)).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Tu progreso" })).toHaveFocus();
  });

  it("keeps the undo of the most recent mark and reads an older one written from the top", async () => {
    const { user } = setup({ workouts: false, data: noLifts(), marks: [byHand(1, "2026-12-01", 90), byHand(2, "2026-12-08", 100)] });
    await user.click(await screen.findByRole("button", { name: /^Quitar 100 kg × 5/ }));
    expect(await screen.findByText(/Has quitado 100 kg × 5/)).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "Apuntar marca" }));
    await user.type(await screen.findByRole("searchbox", { name: "Buscar ejercicio" }), "sentadilla trasera");
    await user.click(await screen.findByRole("button", { name: "Sentadilla trasera con barra" }));
    const load = await screen.findByLabelText("kg");
    await user.clear(load);
    await user.type(load, "70");
    await user.clear(screen.getByLabelText("¿Cuándo?"));
    await user.type(screen.getByLabelText("¿Cuándo?"), "2026-11-02");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    expect(await screen.findByRole("button", { name: /^Quitar 70 kg × 5/ })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /con 2 registros/ })).toBeInTheDocument();
    expect(screen.queryByText(/Has quitado/)).not.toBeInTheDocument();
  });

  it("reaches every other view with one click", async () => {
    const { user, on } = setup();
    for (const [name, view] of [["Mi cuerpo", "body"], ["Historial", "history"], ["Medirte", "assessment"], ["Informes", "reports"], ["Consejos", "recommendations"]]) {
      await user.click(screen.getByRole("button", { name }));
      expect(on.onOpen).toHaveBeenLastCalledWith(view);
    }
  });
});

describe("lifts", () => {
  it("takes the classification from Rust and leaves the rest as few data", () => {
    expect(lifts(dashboard()).map((l) => [l.card.ref_id, l.trend])).toEqual([["barbell-bench-press", "up"]]);
  });

  it("writes each group in a sentence", () => {
    const l = (name: string, trend: Lift["trend"]): Lift => ({ card: card({ key: name, ref_id: name, name }), trend });
    expect(trendSentence([l("Sentadilla", "up"), l("Remo", "up"), l("Press", "same"), l("Curl", "down"), l("Fondos", "few")])).toBe(
      "Suben Sentadilla y Remo. Se mantiene Press. Baja Curl.",
    );
    expect(trendSentence([l("Fondos", "few")])).toMatch(/pocos registros/);
  });
});
