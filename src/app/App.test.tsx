import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../test/fixtures";
import { dashboard } from "../test/dashboardFixtures";
import { view } from "../test/recommendations";
import { mockWorkoutState } from "../test/workoutFixtures";
import { App } from "./App";

describe("App routing", () => {
  it("shows the onboarding when there is no profile", async () => {
    mockBackend({ profile: null });
    render(<App />);
    expect(await screen.findByRole("heading", { name: "Perfil" })).toBeInTheDocument();
    expect(screen.queryByRole("group", { name: /Mapa corporal/ })).not.toBeInTheDocument();
  });

  it("shows the body map when the onboarding is complete, and Settings on demand", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    expect(await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    expect(screen.getByLabelText("Nombre")).toHaveValue("Alex");
  });

  it("goes from the completed onboarding to the body map", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: null });
    render(<App />);
    await screen.findByRole("heading", { name: "Perfil" });
    await user.type(screen.getByLabelText("Nombre"), "Alex");
    await user.type(screen.getByLabelText("Edad"), "34");
    await user.type(screen.getByLabelText("Altura"), "178");
    await user.type(screen.getByLabelText("Peso"), "74");
    await user.click(screen.getByRole("button", { name: /Principiante/ }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Sin material" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Movilidad" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Sábado" }));
    await user.click(screen.getByRole("button", { name: "Guardar y empezar" }));
    expect(await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ })).toBeInTheDocument();
  });

  it("explains when local storage is unavailable", async () => {
    mockBackend({}, {
      get_user_profile: () => {
        throw { kind: "unavailable", field: null, message: "Actualiza Body OS para abrirla; no se ha modificado nada." };
      },
    });
    render(<App />);
    expect(await screen.findByText(/Actualiza Body OS/)).toBeInTheDocument();
  });

  it("opens the library of a muscle from the map and shows the exercise on the map from the library", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    const map = await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
    await user.click(within(map).getByRole("checkbox", { name: /Cuádriceps/ }));
    await user.click(await screen.findByRole("button", { name: "Ver ejercicios" }));
    expect(await screen.findByLabelText("Músculo")).toHaveValue("quadriceps");
    await user.click(await screen.findByRole("button", { name: /^Sentadilla trasera con barra/ }));
    await user.click(await screen.findByRole("button", { name: "Ver en el mapa" }));
    const again = await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
    await waitFor(() => expect(within(again).getByRole("checkbox", { name: /Cuádriceps/ })).toHaveAttribute("data-part", "primary"));
  });

  it("reaches the exercise library from the sidebar", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Ejercicios" }));
    expect(await screen.findByRole("heading", { name: "Ejercicios" })).toBeInTheDocument();
  });

  it("offers to resume an open workout and keeps what was logged when leaving the screen", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState({ active: true });
    mockBackend({ profile: PROFILE }, w.handlers);
    render(<App today="2026-12-08" />);
    const banner = await screen.findByText(/Tienes un entrenamiento en curso: Workout A/);
    await user.click(within(banner).getByRole("button", { name: "Continuar" }));
    const row = within(await screen.findByRole("listitem", { name: "Press de banca con barra" })).getByRole("listitem", { name: /^Serie 1/ });
    await user.type(within(row).getByLabelText("Reps"), "8");
    await user.type(within(row).getByLabelText("Peso (kg)"), "50");
    await user.click(within(row).getByRole("button", { name: "Completar serie 1" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.sets[0]!.completed_at).not.toBeNull());
    await user.click(screen.getByRole("button", { name: "Historial" }));
    await user.click(screen.getByRole("button", { name: "Entrenar" }));
    const again = within(await screen.findByRole("listitem", { name: "Press de banca con barra" })).getByRole("listitem", { name: /^Serie 1/ });
    expect(again).toHaveAccessibleName("Serie 1, completada");
  });

  it("groups every destination in the sidebar and marks the current one", async () => {
    mockBackend({ profile: PROFILE });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    const nav = screen.getByRole("navigation", { name: "Principal" });
    for (const g of ["Hoy", "Entrenamiento", "Progreso"]) expect(within(nav).getByRole("group", { name: g })).toBeInTheDocument();
    const names = ["Inicio", "Entrenar", "Calendario", "Plan", "Ejercicios", "Historial", "Evaluación", "Objetivos", "Informes", "Recomendaciones"];
    for (const n of names) expect(within(nav).getByRole("button", { name: n })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Ajustes" })).toBeInTheDocument();
    expect(within(nav).getByRole("button", { name: "Inicio" })).toHaveAttribute("aria-current", "page");
  });

  it("opens destinations with Cmd/Ctrl + number, but not while typing in a field", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.keyboard("{Control>}5{/Control}");
    expect(await screen.findByRole("heading", { level: 1, name: "Ejercicios" })).toBeInTheDocument();
    const search = await screen.findByLabelText("Buscar");
    await user.click(search);
    await user.keyboard("{Control>}1{/Control}");
    expect(screen.getByRole("heading", { level: 1, name: "Ejercicios" })).toBeInTheDocument();
  });

  it("opens a destination with the Cmd key and ignores keys without a destination", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.keyboard("{Meta>}0{/Meta}");
    expect(screen.getByRole("button", { name: "Inicio" })).toHaveAttribute("aria-current", "page");
    await user.keyboard("{Meta>}5{/Meta}");
    expect(await screen.findByRole("heading", { level: 1, name: "Ejercicios" })).toBeInTheDocument();
  });

  it("explains empty Recomendaciones", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE }, {
      get_recommendations: () => view([]),
      get_recommendation_feedback: () => ({ decisions: [], total: 0, page: 0, usefulness: [], restorable: [] }),
      get_training_settings: () => ({ weight_unit: "kg", equipment_increments: [] }),
    });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Recomendaciones" }));
    expect(await screen.findByText("Sin recomendaciones activas")).toBeInTheDocument();
  });

  it("shows the training settings inside Settings", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE }, { get_training_settings: () => ({ weight_unit: "kg", equipment_increments: [] }) });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    await user.click(screen.getByRole("button", { name: "Entrenamiento" }));
    expect(await screen.findByRole("group", { name: "Unidad de peso" })).toBeInTheDocument();
    expect(screen.getAllByRole("heading", { level: 1 })).toHaveLength(1);
  });

  it("opens Ajustes → Créditos from the credit line of an exercise image", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Ejercicios" }));
    await user.click(await screen.findByRole("button", { name: /Press de banca con barra/ }));
    await user.click(await screen.findByRole("button", { name: "Créditos" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Créditos" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Everkinetic open data" })).toBeInTheDocument();
  });

  it("has exactly one level-1 heading on each destination", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState();
    mockBackend({ profile: PROFILE }, { ...w.handlers, get_plan: () => ({ goal: "hypertrophy", max_session_duration_s: 5400, preferred_session_duration_s: 3600, routines: [] }), get_calendar: () => ({ entries: [], pattern: [], week_start: "2026-12-07" }), get_assessment_library: () => ({ catalog: { version: 1, metrics: [], sources: [] }, custom: [], stop_text: "", referral_text: "" }), get_readiness_check: () => null, get_dashboard: () => dashboard(), get_recommendations: () => view([]), get_recommendation_feedback: () => ({ decisions: [], total: 0, page: 0, usefulness: [], restorable: [] }), get_training_settings: () => ({ weight_unit: "kg", equipment_increments: [] }), list_goals: () => [], get_goal_catalog: () => ({ version: 1, sources: [], skills: [] }), list_reports: () => [] });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    for (const n of ["Inicio", "Entrenar", "Calendario", "Plan", "Ejercicios", "Historial", "Evaluación", "Objetivos", "Informes", "Recomendaciones", "Ajustes"]) {
      await user.click(screen.getByRole("button", { name: n }));
      await waitFor(() => expect(screen.getAllByRole("heading", { level: 1 }).length).toBeGreaterThan(0));
      expect(screen.getAllByRole("heading", { level: 1 }), n).toHaveLength(1);
    }
  });

  it("explains empty Objetivos and Informes and offers the next step", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE }, { list_goals: () => [], get_goal_catalog: () => ({ version: 1, sources: [], skills: [] }), list_reports: () => [] });
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Objetivos" }));
    expect(await screen.findByText("Aún no tienes objetivos")).toBeInTheDocument();
    await user.click(screen.getAllByRole("button", { name: "Nuevo objetivo" })[1]!);
    expect(screen.queryByText("Aún no tienes objetivos")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Informes" }));
    expect(await screen.findByText("Ningún informe abierto")).toBeInTheDocument();
  });

  it("empty history offers to go to Entrenar", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState();
    mockBackend({ profile: PROFILE }, w.handlers);
    render(<App />);
    await screen.findByRole("group", { name: /Mapa corporal/ });
    await user.click(screen.getByRole("button", { name: "Historial" }));
    await user.click(await screen.findByRole("button", { name: "Ir a Entrenar" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Empezar un entrenamiento" })).toBeInTheDocument();
  });
});
