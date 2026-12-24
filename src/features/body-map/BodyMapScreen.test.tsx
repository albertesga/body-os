import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend } from "../../test/fixtures";
import { BodyMapScreen } from "./BodyMapScreen";

const region = (name: RegExp) => within(map()).getByRole("checkbox", { name });
const map = () => screen.getByRole("group", { name: /Mapa corporal/ });

async function setup(init: Parameters<typeof mockBackend>[0] = {}, overrides?: Parameters<typeof mockBackend>[1]) {
  const user = userEvent.setup();
  const backend = mockBackend(init, overrides);
  render(<BodyMapScreen />);
  await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
  return { user, backend };
}

describe("BodyMapScreen", () => {
  it("draws each region as its own interactive SVG element, mirrored on both sides", async () => {
    await setup();
    const biceps = within(map()).getByRole("checkbox", { name: /Bíceps/ });
    expect(biceps.tagName.toLowerCase()).toBe("g");
    expect(biceps.querySelectorAll("path")).toHaveLength(2);
    expect(map().querySelector("image, img")).toBeNull();
  });

  it("switches between anterior and posterior views keeping the selection", async () => {
    const { user } = await setup();
    await user.click(region(/Gastrocnemio/));
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    expect(screen.getByRole("group", { name: /vista posterior/ })).toBeInTheDocument();
    expect(region(/Glúteo mayor/)).toBeInTheDocument();
    expect(within(map()).queryByRole("checkbox", { name: /Bíceps/ })).not.toBeInTheDocument();
    expect(within(map()).getByRole("checkbox", { name: /Gastrocnemio/ })).toHaveAttribute("aria-checked", "true");
  });

  it("shows a tooltip with common and anatomical name on hover", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    await user.hover(region(/Glúteo mayor/));
    const tip = screen.getByRole("tooltip");
    expect(tip).toHaveTextContent("Glúteo mayor");
    expect(tip).toHaveTextContent("Gluteus maximus");
    await user.unhover(region(/Glúteo mayor/));
    expect(screen.queryByRole("tooltip")).not.toBeInTheDocument();
  });

  it("supports single, multiple and modifier selection, and clearing", async () => {
    const { user } = await setup();
    await user.click(region(/Cuádriceps/));
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    await user.click(region(/Isquiotibiales/));
    expect(screen.getByText("2 seleccionados")).toBeInTheDocument();
    await user.click(region(/Isquiotibiales/));
    expect(region(/Isquiotibiales/)).toHaveAttribute("aria-checked", "false");

    await user.click(screen.getByRole("radio", { name: "Individual" }));
    await user.click(region(/Isquiotibiales/));
    expect(screen.getByText("1 seleccionado")).toBeInTheDocument();
    await user.click(region(/Sóleo/));
    expect(region(/Isquiotibiales/)).toHaveAttribute("aria-checked", "false");
    expect(region(/Sóleo/)).toHaveAttribute("aria-checked", "true");

    await user.keyboard("{Shift>}");
    await user.click(region(/Tríceps/));
    await user.keyboard("{/Shift}");
    expect(screen.getByText("2 seleccionados")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Limpiar" }));
    expect(screen.getByText("0 seleccionados")).toBeInTheDocument();
  });

  it("is fully usable with the keyboard", async () => {
    const { user } = await setup();
    const first = within(map()).getAllByRole("checkbox")[0]!;
    act(() => first.focus());
    await user.keyboard("{ArrowDown}");
    expect(document.activeElement).toHaveAccessibleName(/Deltoides lateral/);
    await user.keyboard(" ");
    expect(document.activeElement).toHaveAttribute("aria-checked", "true");
    expect(screen.getByRole("tooltip")).toHaveTextContent("Deltoides lateral");
    expect(screen.getByRole("complementary")).toHaveTextContent("Deltoides lateral");
    await user.keyboard("{Escape}");
    expect(screen.queryByRole("complementary")).not.toBeInTheDocument();
    await user.keyboard("f");
    expect(screen.getByRole("group", { name: /vista posterior/ })).toBeInTheDocument();
  });

  it("shows deep muscles only with the deep layer", async () => {
    const { user } = await setup();
    expect(within(map()).queryByRole("checkbox", { name: /Transverso abdominal/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Capa profunda" }));
    await user.click(within(map()).getByRole("checkbox", { name: /Transverso abdominal/ }));
    expect(within(map()).getByRole("checkbox", { name: /Transverso abdominal/ })).toHaveAttribute("aria-checked", "true");
  });

  it("can select from the list, including regions of the other view", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Ver Romboides" }));
    expect(screen.getByRole("group", { name: /vista posterior/ })).toBeInTheDocument();
    expect(within(map()).getByRole("checkbox", { name: /Romboides/ })).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Romboides" }));
    expect(within(map()).getByRole("checkbox", { name: /Romboides/ })).toHaveAttribute("aria-checked", "true");
  });

  it("shows only the essential controls, with the rest one click away", async () => {
    const { user } = await setup();
    expect(screen.getByRole("radio", { name: "Delante" })).toBeVisible();
    expect(screen.getByRole("radio", { name: "Detrás" })).toBeVisible();
    expect(screen.getByRole("button", { name: "Músculos" })).toHaveAttribute("aria-expanded", "false");
    for (const name of ["Acercar", "Limpiar"]) expect(screen.getByRole("button", { name }), name).not.toBeVisible();
    await user.click(screen.getByText("Más opciones"));
    for (const name of ["Acercar", "Limpiar"]) expect(screen.getByRole("button", { name }), name).toBeVisible();
  });

  it("zooms in and out and regions still respond", async () => {
    const { user } = await setup();
    await user.click(screen.getByText("Más opciones"));
    await user.click(screen.getByRole("button", { name: "Acercar" }));
    await user.click(screen.getByRole("button", { name: "Acercar" }));
    expect(screen.getByRole("button", { name: "Restablecer zoom" })).toHaveTextContent("150%");
    expect(map()).toHaveStyle({ height: "150%" });
    await user.click(region(/Bíceps/));
    expect(region(/Bíceps/)).toHaveAttribute("aria-checked", "true");
    fireEvent.wheel(screen.getByRole("group", { name: /Mapa corporal/ }).parentElement!, { deltaY: 100, ctrlKey: true });
    expect(screen.getByRole("button", { name: "Restablecer zoom" })).toHaveTextContent("125%");
    await user.click(screen.getByRole("button", { name: "Restablecer zoom" }));
    expect(screen.getByRole("button", { name: "Restablecer zoom" })).toHaveTextContent("100%");
  });

  it("shows the detail panel with catalog data and empty, labelled placeholders", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    await user.click(region(/Sóleo/));
    const panel = screen.getByRole("complementary");
    expect(within(panel).getByRole("heading", { name: "Sóleo" })).toBeInTheDocument();
    for (const label of ["Nombre anatómico", "Nombre común", "Función principal", "Ubicación"]) {
      expect(within(panel).getByText(label)).toBeInTheDocument();
    }
    expect(within(panel).getByText(/flexión plantar/)).toBeInTheDocument();
    expect(within(panel).getByRole("button", { name: "Seleccionado" })).toBeInTheDocument();
    expect(within(panel).getByRole("heading", { name: "Ejercicios" })).toBeInTheDocument();
    expect(await within(panel).findByText(/Sin ejercicios seleccionados/)).toBeInTheDocument();
    expect(within(panel).getByText(/Aún no hay métricas/)).toBeInTheDocument();
    await user.click(within(panel).getByRole("button", { name: "Seleccionado" }));
    expect(region(/Sóleo/)).toHaveAttribute("aria-checked", "false");
  });

  it("restores the saved selection and persists every change", async () => {
    const { user, backend } = await setup({ selection: ["latissimus-dorsi", "rhomboids"] });
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    expect(region(/Dorsal ancho/)).toHaveAttribute("aria-checked", "true");
    await user.click(region(/Glúteo medio/));
    await waitFor(() => expect(backend.state.selection).toEqual(["gluteus-medius", "latissimus-dorsi", "rhomboids"]));
  });

  it("keeps UI and storage in step when a failed save is followed by a successful one", async () => {
    let calls = 0;
    const { user, backend } = await setup({ selection: [] }, {
      set_muscle_selection: (a) => {
        calls += 1;
        if (calls === 1) throw { kind: "internal", field: null, message: "x" };
        backend.state.selection = [...(a.regionIds as string[])].sort();
        return backend.state.selection;
      },
    });
    await user.click(region(/Cuádriceps/));
    await user.click(region(/Bíceps/));
    await waitFor(() => expect(calls).toBe(2));
    await waitFor(() => {
      const shown = within(map()).getAllByRole("checkbox").filter((el) => el.getAttribute("aria-checked") === "true").map((el) => el.getAttribute("data-region-id")).sort();
      expect(shown).toEqual(backend.state.selection);
    });
  });

  it("reverts the selection if saving fails", async () => {
    const { user } = await setup({ selection: ["soleus"] }, {
      set_muscle_selection: () => {
        throw { kind: "internal", field: null, message: "Error interno al acceder a los datos locales." };
      },
    });
    await user.click(region(/Cuádriceps/));
    expect(await screen.findByText(/No se ha podido guardar la selección/)).toBeInTheDocument();
    expect(region(/Cuádriceps/)).toHaveAttribute("aria-checked", "false");
  });
});
