import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend } from "../../test/fixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { TrainingSettingsPanel } from "./TrainingSettingsPanel";

describe("TrainingSettingsPanel", () => {
  it("switches the display unit and shows increments in it", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState();
    mockBackend({}, w.handlers);
    render(<TrainingSettingsPanel />);
    expect(await screen.findByLabelText("Barra")).toHaveValue("2,5");
    await user.click(screen.getByRole("button", { name: "Libras (lb)" }));
    await waitFor(() => expect(w.state.unit).toBe("lb"));
    expect(screen.getByLabelText("Barra")).toHaveValue("5,51");
    expect(screen.getByRole("status")).toHaveTextContent("guardados");
  });

  it("rejects an invalid increment with the message from Rust", async () => {
    const user = userEvent.setup();
    mockBackend({}, mockWorkoutState().handlers);
    render(<TrainingSettingsPanel />);
    const bar = await screen.findByLabelText("Barra");
    await user.clear(bar);
    await user.type(bar, "50");
    await user.click(screen.getByRole("button", { name: "Guardar incrementos" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("El incremento debe estar entre 0 y 20 kg.");
  });
});
