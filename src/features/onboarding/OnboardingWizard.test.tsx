import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { OnboardingWizard } from "./OnboardingWizard";

async function fillProfile(user: ReturnType<typeof userEvent.setup>) {
  await user.type(screen.getByLabelText("Nombre"), "Alex");
  await user.type(screen.getByLabelText("Edad"), "34");
  await user.type(screen.getByLabelText("Altura"), "178");
  await user.type(screen.getByLabelText("Peso"), "74,5");
  await user.type(screen.getByLabelText(/Perímetro de cintura/), "82");
  await user.click(screen.getByRole("button", { name: /Intermedio/ }));
}

async function completeAll(user: ReturnType<typeof userEvent.setup>) {
  await fillProfile(user);
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  for (const e of ["Mancuernas", "Bandas elásticas", "Barra de dominadas"]) await user.click(screen.getByRole("button", { name: e }));
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  for (const g of ["Fuerza", "Movilidad", "Hipertrofia"]) await user.click(screen.getByRole("button", { name: g }));
  await user.click(screen.getByRole("radio", { name: "Hipertrofia" }));
  await user.click(screen.getByRole("button", { name: "Siguiente" }));
  for (const d of ["Lunes", "Miércoles", "Viernes"]) await user.click(screen.getByRole("button", { name: d }));
}

describe("OnboardingWizard", () => {
  it("completes the four steps and saves everything in SI units", async () => {
    const user = userEvent.setup();
    const backend = mockBackend();
    const onComplete = vi.fn();
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);

    expect(screen.getByRole("heading", { name: "¿Quién eres?" })).toBeInTheDocument();
    // What the app is, and that the other two modules come later.
    expect(screen.getByText(/Plan OS reúne tu entrenamiento, tus comidas y lo que estudias.*Comida y Aprender los pones en marcha después/)).toBeInTheDocument();
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));

    await waitFor(() => expect(onComplete).toHaveBeenCalled());
    const saves = backend.callsTo("save_user_profile");
    expect(saves).toHaveLength(1);
    expect(saves[0]!.args.input).toEqual({
      display_name: "Alex",
      age_years: 34,
      sex: null,
      height_m: 1.78,
      body_mass_kg: 74.5,
      waist_circumference_m: 0.82,
      training_experience: "intermediate",
      equipment: ["dumbbell", "band", "pull-up-bar"],
      goals: ["strength", "mobility", "hypertrophy"],
      primary_goal: "hypertrophy",
      available_days: ["monday", "wednesday", "friday"],
      preferred_session_duration_s: 3600,
      max_session_duration_s: 5400,
    });
  });

  it("blocks invalid values and keeps data when going back", async () => {
    const user = userEvent.setup();
    mockBackend();
    render(<OnboardingWizard today="2026-12-10" onComplete={() => {}} />);

    await user.type(screen.getByLabelText("Edad"), "12");
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByText(/El nombre es obligatorio/)).toBeInTheDocument();
    expect(screen.getByText(/La edad debe estar entre 16 y 100/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "¿Quién eres?" })).toBeInTheDocument();

    await user.clear(screen.getByLabelText("Edad"));
    await fillProfile(user);
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("heading", { name: "¿Con qué puedes entrenar?" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByText(/al menos una opción/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Atrás" }));
    expect(screen.getByLabelText("Nombre")).toHaveValue("Alex");
    expect(screen.getByLabelText("Peso")).toHaveValue("74,5");
  });

  it("asks for a new primary goal when the primary one is removed", async () => {
    const user = userEvent.setup();
    mockBackend();
    render(<OnboardingWizard today="2026-12-10" onComplete={() => {}} />);
    await fillProfile(user);
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Sin material" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Fuerza" }));
    await user.click(screen.getByRole("button", { name: "Potencia" }));
    expect(screen.getByRole("radio", { name: "Fuerza" })).toBeChecked();
    await user.click(screen.getByRole("button", { name: "Fuerza" }));
    expect(screen.getByRole("radio", { name: "Potencia" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByText(/cuál de tus objetivos es el principal/)).toBeInTheDocument();
  });

  it("shows a Rust validation error on the right step and field", async () => {
    const user = userEvent.setup();
    mockBackend({}, {
      save_user_profile: () => {
        throw { kind: "validation", field: "body_mass_kg", message: "El peso debe estar entre 30 y 300 kg." };
      },
    });
    render(<OnboardingWizard today="2026-12-10" onComplete={() => {}} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    expect(await screen.findByRole("heading", { name: "¿Quién eres?" })).toBeInTheDocument();
    expect(screen.getByLabelText("Peso")).toHaveAttribute("aria-invalid", "true");
  });

  it("keeps the data and allows retrying when saving fails", async () => {
    const user = userEvent.setup();
    let fail = true;
    const backend = mockBackend({}, {
      save_user_profile: (a) => {
        if (fail) throw { kind: "internal", field: null, message: "Error interno al acceder a los datos locales." };
        return a.input;
      },
    });
    const onComplete = vi.fn();
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    expect(await screen.findByText(/puedes reintentar/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Lunes" })).toHaveAttribute("aria-pressed", "true");
    fail = false;
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(onComplete).toHaveBeenCalled());
    expect(backend.callsTo("save_user_profile")).toHaveLength(2);
  });

  it("ends with the plan ready when there are no sessions yet", async () => {
    const user = userEvent.setup();
    const plan = mockPlanState();
    const backend = mockBackend({}, plan.handlers);
    const onComplete = vi.fn();
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(onComplete).toHaveBeenCalled());
    expect(backend.callsTo("apply_training_plan")[0]!.args).toEqual({ today: "2026-12-10" });
    expect(plan.state.routines).toHaveLength(2);
  });

  it("does not touch sessions that already exist", async () => {
    const user = userEvent.setup();
    const backend = mockBackend({}, mockPlanState({ withPlan: true }).handlers);
    const onComplete = vi.fn();
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(onComplete).toHaveBeenCalled());
    expect(backend.callsTo("apply_training_plan")).toHaveLength(0);
  });

  it("keeps the profile when the plan cannot be created", async () => {
    const user = userEvent.setup();
    const backend = mockBackend({}, {
      ...mockPlanState().handlers,
      apply_training_plan: () => {
        throw { kind: "storage", field: null, message: "No se ha podido guardar." };
      },
    });
    const onComplete = vi.fn();
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(onComplete).toHaveBeenCalledWith(expect.objectContaining({ display_name: PROFILE.display_name })));
    expect(backend.state.profile).not.toBeNull();
  });

  it("draws every goal and piece of equipment, and marks the chosen ones", async () => {
    const user = userEvent.setup();
    mockBackend();
    const { container } = render(<OnboardingWizard today="2026-12-10" onComplete={vi.fn()} />);
    expect(await screen.findByRole("button", { name: /el movimiento/ })).toBeInTheDocument();
    await fillProfile(user);
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(screen.getByRole("heading", { name: "¿Con qué puedes entrenar?" })).toHaveFocus();
    expect(container.querySelectorAll(".pick .art-frame")).toHaveLength(12);
    await user.click(screen.getByRole("button", { name: "Mancuernas" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(container.querySelectorAll(".pick .art-frame")).toHaveLength(10);
    await user.click(screen.getByRole("button", { name: "Movilidad" }));
    expect(screen.getByRole("button", { name: "Movilidad" })).toHaveAttribute("aria-pressed", "true");
    // With a single goal there is nothing to choose.
    expect(screen.queryByRole("radiogroup", { name: "Objetivo principal" })).not.toBeInTheDocument();
  });

  it("opens the folded data when it has an error", async () => {
    const user = userEvent.setup();
    mockBackend();
    render(<OnboardingWizard today="2026-12-10" onComplete={vi.fn()} />);
    await fillProfile(user);
    const waist = screen.getByLabelText(/Perímetro de cintura/);
    await user.clear(waist);
    await user.type(waist, "5");
    const fold = waist.closest("details")!;
    expect(fold.open).toBe(false);
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(fold.open).toBe(true);
    expect(waist).toHaveAttribute("aria-invalid", "true");
    fold.open = false;
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    expect(fold.open).toBe(true);
  });

  it("can be completed without the library", async () => {
    const user = userEvent.setup();
    const onComplete = vi.fn();
    mockBackend({}, {
      get_exercise_library: () => {
        throw { kind: "storage", message: "No se puede leer" };
      },
    });
    render(<OnboardingWizard today="2026-12-10" onComplete={onComplete} />);
    await completeAll(user);
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    await waitFor(() => expect(onComplete).toHaveBeenCalled());
  });

  it("sets the duration with one tap and never leaves it over the maximum", async () => {
    const user = userEvent.setup();
    mockBackend();
    render(<OnboardingWizard today="2026-12-10" onComplete={vi.fn()} />);
    await completeAll(user);
    const max = screen.getByLabelText("Duración máxima por sesión");
    await user.click(screen.getByRole("button", { name: "45 min" }));
    expect(screen.getByLabelText("Duración preferida de la sesión")).toHaveValue("45");
    expect(max).toHaveValue("90");
    await user.clear(max);
    await user.type(max, "60");
    await user.click(screen.getByRole("button", { name: "75 min" }));
    expect(max).toHaveValue("75");
  });
});
