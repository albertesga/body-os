import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../test/fixtures";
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
});
