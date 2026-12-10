import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../test/fixtures";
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

  it("reaches the exercise library from the top bar", async () => {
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
});
