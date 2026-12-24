import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { EXERCISES, mockBackend, PROFILE } from "../../test/fixtures";
import { ExercisePicker } from "./ExercisePicker";

const byId = new Map(EXERCISES.exercises.map((e) => [e.id, e]));

describe("ExercisePicker", () => {
  it("shows one zone at a time and marks what is already chosen with its position", async () => {
    const user = userEvent.setup();
    mockBackend({ profile: PROFILE });
    const onPick = vi.fn();
    render(<ExercisePicker byId={byId} chosen={["barbell-back-squat", "box-jump"]} onPick={onPick} />);
    const list = await screen.findByRole("list", { name: "Ejercicios" });
    expect(within(list).getByRole("button", { name: "Press de banca con barra" })).toHaveAttribute("aria-pressed", "false");
    await user.click(screen.getByRole("button", { name: "Pliometría" }));
    const jumps = within(screen.getByRole("list", { name: "Ejercicios" }));
    expect(jumps.getAllByRole("button").every((b) => b.dataset.zone === "plyo")).toBe(true);
    const box = jumps.getByRole("button", { name: "Salto al cajón" });
    expect(box).toHaveAttribute("aria-pressed", "true");
    expect(box).toHaveTextContent("2");
    await user.click(box);
    expect(onPick).toHaveBeenCalledWith(byId.get("box-jump"));
  });

  it("searches and says so when nothing matches", async () => {
    const user = userEvent.setup();
    const backend = mockBackend({ profile: PROFILE });
    render(<ExercisePicker byId={byId} first={{ title: "De tu plan", ids: ["barbell-curl"] }} onPick={() => {}} />);
    expect(await screen.findByRole("list", { name: "De tu plan" })).toHaveTextContent("Curl con barra");
    await user.type(screen.getByLabelText("Buscar ejercicio"), "zzzz");
    expect(await screen.findByRole("status")).toHaveTextContent("No hay ejercicios con esa búsqueda");
    await waitFor(() => expect(backend.callsTo("search_exercises").at(-1)!.args.filters).toMatchObject({ query: "zzzz", my_equipment_only: false }));
  });
});
