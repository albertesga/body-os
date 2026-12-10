import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ActiveSelection } from "../../ipc/bindings/ActiveSelection";
import { mockBackend } from "../../test/fixtures";
import { BodyMapScreen } from "./BodyMapScreen";

const sel = (muscle: string, ex: string, role: ActiveSelection["role"]): ActiveSelection => ({ muscle_id: muscle, exercise_id: ex, role, alternative_for: null, started_at: "t" });
const map = () => screen.getByRole("group", { name: /Mapa corporal/ });

async function setup(init: Parameters<typeof mockBackend>[0] = {}, props: Parameters<typeof BodyMapScreen>[0] = {}) {
  const user = userEvent.setup();
  const backend = mockBackend(init);
  render(<BodyMapScreen {...props} />);
  await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
  return { user, backend };
}

describe("body map and exercises", () => {
  it("says a muscle has no selected exercises and offers the library", async () => {
    const onOpenLibrary = vi.fn();
    const { user } = await setup({}, { onOpenLibrary });
    await user.click(within(map()).getByRole("checkbox", { name: /Bíceps/ }));
    const panel = screen.getByRole("complementary");
    expect(await within(panel).findByText("Sin ejercicios seleccionados.")).toBeInTheDocument();
    expect(within(panel).getByText("Sin cubrir")).toBeInTheDocument();
    await user.click(within(panel).getByRole("button", { name: "Ver ejercicios" }));
    expect(onOpenLibrary).toHaveBeenCalledWith("biceps-brachii");
  });

  it("shows the reference and other selected exercises with their coverage", async () => {
    const { user } = await setup({ exerciseSelection: [sel("pectoralis-major", "barbell-bench-press", "reference"), sel("pectoralis-major", "dumbbell-fly", "secondary")] });
    await user.click(within(map()).getByRole("checkbox", { name: /Pectoral superior/ }));
    const panel = screen.getByRole("complementary");
    const list = await within(panel).findByRole("region", { name: "Ejercicios" });
    expect(within(list).getByText("Press de banca con barra").closest("li")).toHaveTextContent("Referencia");
    expect(within(list).getByText("Aperturas con mancuernas").closest("li")).toHaveTextContent("Secundario");
    expect(within(panel).getByText("Cubierto")).toBeInTheDocument();
  });

  it("highlights primary and secondary muscles of an exercise differently, and clears with Escape", async () => {
    const { user } = await setup({ exerciseSelection: [sel("pectoralis-major", "barbell-bench-press", "reference")] });
    await user.click(within(map()).getByRole("checkbox", { name: /Pectoral superior/ }));
    await user.click(await within(screen.getByRole("complementary")).findByRole("button", { name: "Press de banca con barra" }));

    const part = (name: RegExp) => within(map()).getByRole("checkbox", { name }).getAttribute("data-part");
    expect(part(/Pectoral superior/)).toBe("primary");
    expect(part(/Pectoral inferior/)).toBe("primary");
    expect(part(/Deltoides anterior/)).toBe("secondary");
    expect(part(/Recto abdominal/)).toBeNull();
    expect(within(map()).getByRole("checkbox", { name: /Deltoides anterior/ })).toHaveAccessibleName(/participa como secundario/);
    await user.click(screen.getByRole("radio", { name: "Posterior" }));
    expect(part(/Tríceps/)).toBe("secondary");
    expect(screen.getByRole("note")).toHaveTextContent(/participación funcional, no activación medida/);

    await user.keyboard("{Escape}");
    await waitFor(() => expect(within(map()).getByRole("checkbox", { name: /Tríceps/ }).getAttribute("data-part")).toBeNull());
    expect(screen.queryByRole("note")).not.toBeInTheDocument();
  });

  it("coverage mode colours regions by the current exercise selection", async () => {
    const { user } = await setup({ exerciseSelection: [sel("latissimus-dorsi", "pull-up", "reference")] });
    await waitFor(() => expect(screen.getByRole("button", { name: "Cobertura" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Cobertura" }));
    const cov = (name: RegExp) => within(map()).getByRole("checkbox", { name }).getAttribute("data-coverage");
    expect(cov(/Bíceps/)).toBe("secondary-only");
    expect(cov(/Pectoral superior/)).toBe("none");
    await user.click(screen.getByRole("radio", { name: "Posterior" }));
    expect(cov(/Dorsal ancho/)).toBe("covered");
  });

  it("starts with an exercise highlighted when coming from the library", async () => {
    await setup({}, { initialHighlightId: "barbell-back-squat" });
    const part = (name: RegExp) => within(map()).getByRole("checkbox", { name }).getAttribute("data-part");
    await waitFor(() => expect(part(/Cuádriceps/)).toBe("primary"));
    expect(part(/Aductores/)).toBe("secondary");
    expect(screen.getByRole("note")).toHaveTextContent("Sentadilla trasera con barra");
  });
});
