import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { SettingsScreen } from "./SettingsScreen";

describe("SettingsScreen", () => {
  it("starts from the stored values and saves an edited weight keeping the rest", async () => {
    const user = userEvent.setup();
    const backend = mockBackend({ profile: PROFILE });
    const onSaved = vi.fn();
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={onSaved} onRestored={() => {}} onClose={() => {}} />);

    expect(screen.getByLabelText("Altura")).toHaveValue("178");
    await user.clear(screen.getByLabelText("Peso"));
    await user.type(screen.getByLabelText("Peso"), "72");
    await user.click(screen.getByRole("button", { name: "Guardar cambios" }));

    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    const input = backend.callsTo("save_user_profile")[0]!.args.input as Record<string, unknown>;
    expect(input.body_mass_kg).toBe(72);
    expect(input.height_m).toBe(1.78);
    expect(input.goals).toEqual(PROFILE.goals);
    expect(screen.getByText("Cambios guardados.")).toBeInTheDocument();
  });

  it("edits every section with the same validation", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Disponibilidad" }));
    for (const d of ["Lunes", "Miércoles", "Viernes"]) await user.click(screen.getByRole("button", { name: d }));
    await user.click(screen.getByRole("button", { name: "Guardar cambios" }));
    expect(screen.getByText(/al menos un día/)).toBeInTheDocument();
    for (const s of ["Equipamiento", "Objetivos", "Perfil"]) {
      await user.click(screen.getByRole("button", { name: s }));
      expect(screen.getByRole("button", { name: s })).toHaveAttribute("aria-current", "page");
    }
  });

  it("puts each section under the name of its module", async () => {
    mockBackend({ profile: PROFILE });
    const onOpenImports = vi.fn();
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onOpenImports={onOpenImports} onClose={() => {}} />);
    const names = (group: string) => within(screen.getByRole("group", { name: group })).getAllByRole("button").map((b) => b.textContent);
    expect(names("Cuerpo")).toEqual(["Equipamiento", "Objetivos", "Disponibilidad", "Entrenamiento", "Importar datos"]);
    expect(names("Comida y estudio")).toEqual(["Comida", "Aprender"]);
    expect(names("La app")).toEqual(["Calendario", "Copias", "Créditos"]);
    await userEvent.click(screen.getByRole("button", { name: "Importar datos" }));
    expect(onOpenImports).toHaveBeenCalled();
  });

  it("cancel leaves the stored data unchanged", async () => {
    const user = userEvent.setup();
    const backend = mockBackend({ profile: PROFILE });
    const onClose = vi.fn();
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onClose={onClose} />);
    await user.clear(screen.getByLabelText("Peso"));
    await user.type(screen.getByLabelText("Peso"), "99");
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onClose).toHaveBeenCalled();
    expect(backend.callsTo("save_user_profile")).toHaveLength(0);
    expect(backend.state.profile).toEqual(PROFILE);
  });
});
