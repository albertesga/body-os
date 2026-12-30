import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { Mark } from "../../ipc/bindings/Mark";
import type { Recommendation } from "../../ipc/bindings/Recommendation";
import type { SetValues } from "../../ipc/bindings/SetValues";
import type { WorkoutView } from "../../ipc/bindings/WorkoutView";
import type { WorkoutExercise } from "../../ipc/bindings/WorkoutExercise";
import { EXERCISES, mockBackend, PROFILE } from "../../test/fixtures";
import { mockWorkoutState, T0 } from "../../test/workoutFixtures";
import { GuidedWorkout } from "./GuidedWorkout";
import { markText, recommendationTarget } from "./labels";
import { alternatives } from "./SwapPicker";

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
async function completeAll(user: ReturnType<typeof userEvent.setup>, sets = 4) {
  for (let i = 0; i < sets; i++) {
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

  it("saves what is typed without completing the set, also when leaving at once", async () => {
    const { user, w, onExit } = setup();
    const load = screen.getByLabelText("kg");
    await user.clear(load);
    await user.type(load, "62,5");
    await user.click(screen.getByRole("button", { name: "2" }));
    await user.click(screen.getByRole("button", { name: "Salir y seguir más tarde" }));
    await waitFor(() => expect(onExit).toHaveBeenCalled());
    const first = w.state.session!.exercises[0]!.sets[0]!;
    expect(first).toMatchObject({ completed_at: null, values: { load_kg: 62.5, reps: 5, rir: 2 } });
  });

  it("keeps what is typed when going to the list or to another exercise at once", async () => {
    const { user } = setup();
    const load = screen.getByLabelText("kg");
    await user.clear(load);
    await user.type(load, "62,5");
    await user.click(screen.getByRole("button", { name: /^2\. Dominada prona/ }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Dominada prona"));
    await user.click(screen.getByRole("button", { name: /^1\. Press de banca con barra/ }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Press de banca con barra"));
    expect(screen.getByLabelText("kg")).toHaveValue("62,5");
    await user.click(screen.getByRole("button", { name: "Añadir 2,5 kg" }));
    await user.click(screen.getByRole("button", { name: "Ver lista" }));
    const bench = await screen.findByRole("listitem", { name: "Press de banca con barra" });
    expect(within(bench).getAllByLabelText(/^(Peso|Carga)/)[0]).toHaveValue("65");
  });

  it("shows the clip and the tutorial of the exercise", async () => {
    const { user, backend } = setup({
      prepare: (w) => {
        w.handlers.get_app_preferences = () => ({ online_videos: true });
        w.handlers.get_tutorial_url = () => "http://localhost:50123/v/x";
      },
    });
    expect(await screen.findByLabelText("Vídeo: Press de banca con barra")).toBeInTheDocument();
    const videos = await screen.findByRole("list", { name: "Ver tutorial" });
    await user.click(within(videos).getAllByRole("button")[0]!);
    expect(await screen.findByTitle("Tutorial: Press de banca con barra")).toBeInTheDocument();
    expect(backend.callsTo("get_tutorial_url")[0]!.args).toEqual({
      exerciseId: "barbell-bench-press",
      youtubeId: EXERCISES.exercises.find((e) => e.id === "barbell-bench-press")!.tutorial!.youtube_id,
    });
  });

  it("proposes the set just done for the next one, and the accepted target before it", async () => {
    const { user, w } = setup();
    await user.click(screen.getByRole("button", { name: "Añadir 2,5 kg" }));
    await user.click(done());
    await user.click(await screen.findByRole("button", { name: "Seguir ya" }));
    expect(await screen.findByLabelText("kg")).toHaveValue("102,5");
    expect(w.state.session!.exercises[0]!.sets[1]!.values.load_kg).toBe(102.5);
  });

  it("uses the draft edited in the list, even if it was still waiting to be saved", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Ver lista" }));
    const bench = await screen.findByRole("listitem", { name: "Press de banca con barra" });
    await user.click(within(bench).getByRole("button", { name: "Restar 2,5 kg en Serie 1" }));
    await user.click(screen.getByRole("button", { name: "Volver a la sesión guiada" }));
    expect(await screen.findByLabelText("kg")).toHaveValue("97,5");
  });

  it("asks for seconds, not repetitions, in timed exercises", async () => {
    const { user, backend } = setup({
      prepare: (w) => {
        const e = w.state.session!.exercises[0]!;
        Object.assign(e, { planned: { ...e.planned, reps: null, duration_s: { min: 30, max: 45 } } });
        for (const x of e.sets) Object.assign(x.values, { reps: null, load_kg: null });
      },
    });
    expect(screen.getByText(/Aguanta entre 30 y 45 segundos/)).toBeInTheDocument();
    expect(screen.getByLabelText("segundos")).toHaveValue("30");
    expect(screen.queryByText(/Cuántas más/)).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("kg"), "0");
    await user.click(done());
    await screen.findByRole("timer");
    expect(backend.callsTo("complete_workout_set")[0]!.args.input).toMatchObject({ reps: null, duration_s: 30 });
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
  });

  it("needs the number to skip because of pain and says when it could not be saved", async () => {
    const { user } = setup({
      prepare: (w) => {
        w.handlers.save_workout_set = () => {
          throw { kind: "unavailable", field: null, message: "No se ha podido guardar." };
        };
      },
    });
    await user.click(screen.getByRole("button", { name: "Me duele" }));
    const pain = screen.getByRole("region", { name: "Me duele" });
    const skip = within(pain).getByRole("button", { name: "Saltar este ejercicio" });
    expect(skip).toBeDisabled();
    await user.click(within(pain).getByRole("button", { name: "7" }));
    expect(await within(pain).findByRole("alert")).toHaveTextContent("No se ha podido guardar.");
    expect(skip).toBeDisabled();
  });

  it("proposes no increase for an exercise stopped by pain", async () => {
    const { user } = setup({ last: { "barbell-bench-press": [values(100, 10)] } });
    await user.click(done());
    await user.click(await screen.findByRole("button", { name: "Seguir ya" }));
    await user.click(await screen.findByRole("button", { name: "Me duele" }));
    await user.click(screen.getByRole("button", { name: "7" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Saltar este ejercicio" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Saltar este ejercicio" }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Dominada prona"));
    await user.click(screen.getByRole("button", { name: "Saltar" }));
    const bench = await screen.findByRole("list", { name: "Ejercicios hechos" });
    expect(bench).toHaveTextContent(/profesional sanitario/);
    expect(bench).not.toHaveTextContent("102,5");
  });

  it("does not count as done a session where everything was skipped", async () => {
    const { user, w, onExit } = setup();
    await user.click(screen.getByRole("button", { name: "Saltar" }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Dominada prona"));
    await user.click(screen.getByRole("button", { name: "Saltar" }));
    expect(await screen.findByRole("heading", { level: 1, name: "No has hecho ninguna serie" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Salir sin entrenar" }));
    await waitFor(() => expect(onExit).toHaveBeenCalled());
    expect(w.state.closed[0]).toMatchObject({ status: "cancelled" });
  });

  it("keeps the focus inside when the button that was pressed goes away", async () => {
    const { user } = setup();
    await user.click(done());
    await screen.findByRole("timer");
    expect(screen.getByRole("dialog")).toContainElement(document.activeElement as HTMLElement);
  });

  it("changes an exercise for a drawn alternative", async () => {
    const { user, w } = setup();
    await user.click(await screen.findByRole("button", { name: "Cambiar ejercicio" }));
    const picker = await screen.findByRole("dialog", { name: /Cambiar/ });
    await user.click(within(picker).getByRole("button", { name: /Press de banca con mancuernas/ }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Press de banca con mancuernas"));
    expect(w.state.session!.exercises[0]!.exercise_id).toBe("dumbbell-bench-press");
  });

  it("leaves the very demanding alternatives for the end", () => {
    const ids = alternatives({ exercise_id: "barbell-overhead-press" } as WorkoutExercise, EXERCISES.exercises).map((e) => e.id);
    const demanding = new Set(EXERCISES.exercises.filter((e) => e.only_on_request).map((e) => e.id));
    const first = ids.findIndex((id) => demanding.has(id));
    expect(first).toBeGreaterThan(0);
    expect(ids).toContain("push-press");
    expect(ids.slice(first).every((id) => demanding.has(id))).toBe(true);
  });

  it("never swaps strength for a jump or a stretch of the same pattern", () => {
    const kinds = (id: string) => new Set(alternatives({ exercise_id: id } as WorkoutExercise, EXERCISES.exercises).map((e) => e.prescription_kind));
    expect(kinds("barbell-bench-press")).not.toContain("plyometric");
    expect([...kinds("wall-calf-stretch")]).toEqual(["mobility"]);
  });

  it("opens the full list and comes back", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Ver lista" }));
    expect(await screen.findByRole("listitem", { name: "Dominada prona" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Volver a la sesión guiada" }));
    expect(await screen.findByRole("button", { name: "Serie hecha" })).toBeInTheDocument();
  });

  it("refers to a professional next to an exercise skipped because of pain", async () => {
    const { user } = setup();
    await user.click(screen.getByRole("button", { name: "Me duele" }));
    await user.click(screen.getByRole("button", { name: "7" }));
    await waitFor(() => expect(screen.getByRole("button", { name: "Saltar este ejercicio" })).toBeEnabled());
    await user.click(screen.getByRole("button", { name: "Saltar este ejercicio" }));
    await waitFor(() => expect(exercise()).toHaveTextContent("Dominada prona"));
    await completeAll(user, 2);
    expect(screen.getByText(/^Saltados: Press de banca con barra \(dolor 7\/10\)/)).toHaveTextContent(/consulta a un profesional sanitario/);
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

  it("loads the bar with what was done and gives no time for a session left open for hours", async () => {
    const { user } = setup({ prepare: (w) => void (w.state.now += 9 * 3600_000) });
    await completeAll(user);
    expect(screen.getByRole("img", { name: "2 ejercicios hechos" })).toBeInTheDocument();
    expect(screen.getByText("4 series.")).toBeInTheDocument();
    expect(screen.queryByText(/minuto/)).not.toBeInTheDocument();
  });

  it("speaks of repetitions, never of 0 kg, for bodyweight marks and targets", () => {
    const mark = (value: number, reps: number | null): Mark => ({ kind: "load", value, reps, e1rm_excluded: null, without_rir: false }) as unknown as Mark;
    expect(markText(mark(0, 7), "kg")).toBe("7 repeticiones");
    expect(markText(mark(0, 1), "kg")).toBe("1 repetición");
    expect(markText(mark(10, 7), "kg")).toBe("10 kg × 7");
    const target = (load_kg: number | null) => ({ load_kg, reps_target: [7, 8] }) as unknown as Recommendation;
    expect(recommendationTarget(target(0), "kg")).toBe("7, 8 repeticiones");
    expect(recommendationTarget(target(5), "kg")).toBe("5 kg × 7, 8");
  });

  it("leaves without losing anything", async () => {
    const { user, w, onExit } = setup();
    await user.click(screen.getByRole("button", { name: "Salir y seguir más tarde" }));
    await waitFor(() => expect(onExit).toHaveBeenCalled());
    expect(w.state.session).not.toBeNull();
  });
});
