import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { SetValues } from "../../ipc/bindings/SetValues";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockWorkoutState, T0 } from "../../test/workoutFixtures";
import { GuidedWorkout } from "./GuidedWorkout";

const values = (load_kg: number, reps: number): SetValues => ({ load_kg, reps, duration_s: null, rir: 2, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false });

function setup(o: Parameters<typeof mockWorkoutState>[0] & { prepare?: (w: ReturnType<typeof mockWorkoutState>) => void } = {}) {
  const w = mockWorkoutState({ active: true, last: { "barbell-bench-press": [values(100, 5)] }, ...o });
  o.prepare?.(w);
  const backend = mockBackend({ profile: PROFILE }, w.handlers);
  const onExit = vi.fn();
  render(<GuidedWorkout initial={w.handlers.get_active_workout!({}) as WorkoutView} now={() => w.state.now} onExit={onExit} />);
  return { user: userEvent.setup(), backend, w, onExit };
}
const done = () => screen.getByRole("button", { name: "Serie hecha" });
const exercise = () => screen.getByRole("heading", { level: 1 });
/** Completes sets and skips the rests until the review appears. */
async function completeAll(user: ReturnType<typeof userEvent.setup>) {
  for (let i = 0; i < 4; i++) {
    await user.click(await screen.findByRole("button", { name: "Serie hecha" }));
    const go = await screen.findByRole("button", { name: /Seguir ya|Guardar y terminar/ });
    if (go.textContent === "Seguir ya") await user.click(go);
  }
}

describe("GuidedWorkout", () => {
  it("shows one exercise with last time's values, saves the set and starts the rest", async () => {
    const { user, backend, w } = setup();
    expect(exercise()).toHaveTextContent("Press de banca con barra");
    expect(screen.getByText(/Serie 1 de 2\. Haz de 6 a 10 repeticiones/)).toBeInTheDocument();
    expect(screen.getByLabelText("kg")).toHaveValue("100");
    expect(screen.getByLabelText("repeticiones")).toHaveValue("5");
    await user.click(done());
    expect(await screen.findByRole("timer")).toHaveTextContent("2:00");
    expect(screen.getByText("Después: Press de banca con barra, serie 2 de 2")).toBeInTheDocument();
    expect(backend.callsTo("complete_workout_set")[0]!.args.input).toMatchObject({ load: 100, unit: "kg", reps: 5, rir: null });
    expect(w.state.session!.exercises[0]!.sets[0]!.values).toMatchObject({ load_kg: 100, reps: 5, rir: null });
    await user.click(screen.getByRole("button", { name: "Seguir ya" }));
    expect(await screen.findByText(/Serie 2 de 2/)).toBeInTheDocument();
  });

  it("goes on by itself when the rest is over", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true, toFake: ["setInterval", "clearInterval"] });
    try {
      const { user, w } = setup();
      await user.click(done());
      await screen.findByRole("timer");
      w.state.now += 121_000;
      act(() => void vi.advanceTimersByTime(1000));
      expect(await screen.findByText(/Serie 2 de 2/)).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("never makes up a load without history", async () => {
    const { user } = setup({ last: {} });
    expect(screen.getByLabelText("kg")).toHaveValue("");
    expect(screen.getByText(/Es tu primera vez con este ejercicio/)).toBeInTheDocument();
    expect(done()).toBeDisabled();
    await user.type(screen.getByLabelText("kg"), "40");
    expect(done()).toBeEnabled();
  });

  it("saves the effort as RIR only when it is answered, and the dials change the values", async () => {
    const { user, backend } = setup();
    await user.click(screen.getByRole("button", { name: "Añadir 2,5 kg" }));
    await user.click(screen.getByRole("button", { name: "Añadir 1 repetición" }));
    await user.click(screen.getByRole("button", { name: "4 o más" }));
    await user.click(done());
    await screen.findByRole("timer");
    expect(backend.callsTo("complete_workout_set")[0]!.args.input).toMatchObject({ load: 102.5, reps: 6, rir: 4 });
  });

  it("reopens on the first pending set", () => {
    setup({
      prepare: (w) => {
        const s = w.state.session!;
        for (const x of [...s.exercises[0]!.sets, s.exercises[1]!.sets[0]!]) x.completed_at = new Date(T0).toISOString();
        s.exercises[0]!.status = "done";
      },
    });
    expect(exercise()).toHaveTextContent("Dominada prona");
    expect(screen.getByText(/Serie 2 de 2/)).toBeInTheDocument();
    expect(screen.queryByLabelText("kg")).not.toBeInTheDocument();
  });

  it("records pain, shows the health advice and offers to skip the exercise", async () => {
    const { user, w } = setup();
    await user.click(screen.getByRole("button", { name: "Me duele" }));
    const pain = screen.getByRole("region", { name: "Me duele" });
    expect(within(pain).getByRole("note")).toHaveTextContent(/profesional/);
    await user.click(within(pain).getByRole("button", { name: "4" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.sets[0]!.values.pain).toBe(4));
    await user.click(within(pain).getByRole("button", { name: "Saltar este ejercicio" }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Dominada prona"));
    expect(w.state.session!.exercises[0]!.status).toBe("skipped");
    expect(w.state.session!.note).toContain("Dolor 4/10 en Press de banca con barra.");
  });

  it("changes an exercise for a drawn alternative", async () => {
    const { user, w } = setup();
    await user.click(await screen.findByRole("button", { name: "Cambiar ejercicio" }));
    const picker = await screen.findByRole("dialog", { name: /Cambiar/ });
    await user.click(within(picker).getByRole("button", { name: /Press de banca con mancuernas/ }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Press de banca con mancuernas"));
    expect(w.state.session!.exercises[0]!.exercise_id).toBe("dumbbell-bench-press");
  });

  it("opens the full list and comes back", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Ver lista" }));
    expect(await screen.findByRole("listitem", { name: "Dominada prona" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Volver a la sesión guiada" }));
    expect(done()).toBeInTheDocument();
  });

  it("ends with the summary and the progression decisions, and closes the session", async () => {
    const { user, w, onExit } = setup({ last: { "barbell-bench-press": [values(100, 10)] } });
    await completeAll(user);
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Última serie, hecha");
    expect(screen.getByText(/^4 series en/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Apuntar el objetivo de Press de banca con barra" }));
    expect(await screen.findByText("Apuntado")).toBeInTheDocument();
    expect(w.state.targets["barbell-bench-press"]).toMatchObject({ load_kg: 102.5 });
    await user.click(screen.getByRole("button", { name: "Guardar y terminar" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Sesión A, hecha" })).toBeInTheDocument();
    expect(w.state.closed[0]).toMatchObject({ status: "completed" });
    await user.click(screen.getAllByRole("button", { name: "Volver a Hoy" }).at(-1)!);
    expect(onExit).toHaveBeenCalled();
  });

  it("leaves without losing anything", async () => {
    const { user, w, onExit } = setup();
    await user.click(screen.getByRole("button", { name: "Salir y seguir más tarde" }));
    expect(onExit).toHaveBeenCalled();
    expect(w.state.session).not.toBeNull();
  });
});
