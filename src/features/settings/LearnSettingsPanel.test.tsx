import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { LEARN_NEEDS_SETUP, mockLearnState, type LearnOptions } from "../../test/learnFixtures";
import { SettingsScreen } from "./SettingsScreen";

async function setup(o: LearnOptions = {}) {
  const learn = mockLearnState(o);
  const backend = mockBackend({ profile: PROFILE }, learn.handlers);
  render(<SettingsScreen profile={PROFILE} onSaved={() => {}} onClose={() => {}} />);
  const user = userEvent.setup();
  await user.click(screen.getByRole("button", { name: "Aprender" }));
  return { user, learn, backend };
}

describe("Settings of Aprender", () => {
  it("changes the answers of the setup and keeps the rest", async () => {
    const { user, learn } = await setup();
    const form = await screen.findByRole("form", { name: "Aprender" });
    expect(within(form).getByRole("button", { name: "Inglés, preferencia 1" })).toHaveAttribute("aria-pressed", "true");
    await user.click(within(form).getByRole("button", { name: "Inglés, preferencia 1" }));
    await user.click(within(form).getByRole("button", { name: "30 min" }));
    await user.click(within(form).getByRole("button", { name: "Por la mañana" }));
    await user.click(within(form).getByRole("button", { name: "60 min como mucho" }));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(await within(form).findByRole("status")).toHaveTextContent("Cambios guardados.");
    expect(learn.state.learn.settings).toEqual({ domains: ["history", "rhetoric", "humor"], englishLevel: "B1", dailyMinutes: 30, studyDays: [0, 1, 2, 3, 4], sessionMax: 60, timeSlot: "morning" });
  });

  it("does not save without a day", async () => {
    const { user, backend } = await setup();
    const form = await screen.findByRole("form", { name: "Aprender" });
    for (const d of ["Lunes", "Martes", "Miércoles", "Jueves", "Viernes"]) await user.click(within(form).getByRole("button", { name: d }));
    await user.click(within(form).getByRole("button", { name: "Guardar cambios" }));
    expect(within(form).getAllByRole("alert").map((a) => a.textContent)).toEqual(["Elige al menos un día.", "Revisa lo marcado."]);
    expect(backend.callsTo("learn_save_profile")).toHaveLength(0);
  });

  it("adds a domain of the user, chosen and without a path", async () => {
    const { user, learn } = await setup();
    const form = await screen.findByRole("form", { name: "Tema propio" });
    await user.type(within(form).getByLabelText("Nombre del tema"), "Filosofía");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    expect(await screen.findByRole("button", { name: "Filosofía, preferencia 5" })).toHaveAttribute("aria-pressed", "true");
    await user.click(screen.getByRole("button", { name: "Guardar cambios" }));
    expect(await screen.findByText("Cambios guardados.")).toBeInTheDocument();
    expect(learn.state.learn.settings!.domains).toContain("filosofia");
    await user.type(within(form).getByLabelText("Nombre del tema"), "filosofia");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    expect(await within(form).findByRole("alert")).toHaveTextContent("Ya hay un tema con ese nombre.");
  });

  it("changes the daily limits, only with whole numbers that the engine accepts", async () => {
    const { user, learn } = await setup();
    const form = await screen.findByRole("form", { name: "Límites diarios" });
    const reviews = within(form).getByLabelText("Repasos al día, como mucho");
    const before = { ...learn.state.settings };
    const save = async (v: string) => {
      await user.clear(reviews);
      await user.type(reviews, v);
      await user.click(within(form).getByRole("button", { name: "Guardar límites" }));
    };
    await save("dos");
    expect(within(form).getByRole("alert")).toHaveTextContent("Escribe números enteros.");
    await save("5000");
    expect(await within(form).findByRole("alert")).toHaveTextContent("entre 1 y 1000");
    await save("40");
    expect(await within(form).findByRole("status")).toHaveTextContent("Límites guardados.");
    expect(learn.state.settings).toEqual({ ...before, maxReviewsPerDay: 40 });
  });

  it("says where to start while Aprender is not set up", async () => {
    await setup({ state: LEARN_NEEDS_SETUP });
    expect(await screen.findByText(/todavía no está configurado/)).toBeInTheDocument();
  });
});
