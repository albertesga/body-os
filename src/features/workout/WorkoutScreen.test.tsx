import { act, createEvent, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../../ipc/api";
import type { RestTimer } from "../../ipc/bindings/RestTimer";
import { mockBackend } from "../../test/fixtures";
import { T0, mockWorkoutState } from "../../test/workoutFixtures";
import { RestTimerBar, remainingS } from "./RestTimerBar";
import { WorkoutScreen } from "./WorkoutScreen";

const LAST = { "barbell-bench-press": [{ load_kg: 60, reps: 8, duration_s: null, rir: 2, rpe: null, rest_s: 120, pain: null, note: null, is_warmup: false }] };

async function setup(opts: Parameters<typeof mockWorkoutState>[0] = {}) {
  const user = userEvent.setup();
  const w = mockWorkoutState({ active: true, last: LAST, ...opts });
  mockBackend({}, w.handlers);
  const initial = (await api.getActiveWorkout())!;
  const onClosed = vi.fn();
  render(<WorkoutScreen initial={initial} now={() => w.state.now} onClosed={onClosed} />);
  return { user, w, onClosed };
}

const card = (name: string) => screen.getByRole("listitem", { name: new RegExp(name) });
const setRow = (scope: HTMLElement, n: number) => within(scope).getByRole("listitem", { name: new RegExp(`^Serie ${n}`) });

describe("WorkoutScreen", () => {
  afterEach(() => vi.useRealTimers());

  it("shows the planned session with previous load, target RIR and rest", async () => {
    await setup();
    expect(screen.getByRole("heading", { name: "Sesión A" })).toBeInTheDocument();
    expect(screen.getByText(/versión 2/)).toBeInTheDocument();
    expect(screen.getByText(/Duración prevista: 60 min/)).toBeInTheDocument();
    const bench = card("Press de banca con barra");
    expect(within(bench).getByText(/Última vez: 60 kg × 8/)).toBeInTheDocument();
    expect(within(bench).getByText("RIR 2")).toBeInTheDocument();
    expect(within(bench).getByText("2:00")).toBeInTheDocument();
    expect(screen.getByLabelText(/Progreso: 0\/4 series/)).toBeInTheDocument();
    // Prefilled from the last session.
    expect(within(setRow(bench, 1)).getByLabelText("Peso (kg)")).toHaveValue("60");
  });

  it("autosaves a draft set without completing it", async () => {
    const { user, w } = await setup();
    const row = setRow(card("Press de banca con barra"), 1);
    await user.click(within(row).getByRole("button", { name: "Sumar 1 repetición en Serie 1" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.sets[0]!.values.reps).toBe(9), { timeout: 2000 });
    expect(w.state.session!.exercises[0]!.sets[0]!.completed_at).toBeNull();
  });

  it("shows in the next sets the load just used, not in the ones already changed", async () => {
    const { user } = await setup();
    const bench = card("Press de banca con barra");
    await user.click(within(setRow(bench, 1)).getByRole("button", { name: "Sumar 2,5 kg en Serie 1" }));
    await user.click(within(setRow(bench, 1)).getByRole("button", { name: "Completar serie 1" }));
    await waitFor(() => expect(within(setRow(bench, 2)).getByLabelText("Peso (kg)")).toHaveValue("62,5"));
  });

  it("completes a set with one tap, starts the rest timer and updates progress", async () => {
    const { user, w } = await setup();
    const bench = card("Press de banca con barra");
    const row = setRow(bench, 1);
    await user.click(within(row).getByRole("button", { name: "Sumar 2,5 kg en Serie 1" }));
    await user.click(within(row).getByRole("button", { name: "Completar serie 1" }));
    await waitFor(() => expect(screen.getByRole("timer")).toHaveTextContent("2:00"));
    expect(w.state.session!.exercises[0]!.sets[0]!.values.load_kg).toBe(62.5);
    expect(screen.getByLabelText(/Progreso: 1\/4 series/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Sumar 15 segundos" }));
    await waitFor(() => expect(screen.getByRole("timer")).toHaveTextContent("2:15"));
    await user.click(screen.getByRole("button", { name: "Saltar descanso" }));
    await waitFor(() => expect(screen.queryByRole("timer")).not.toBeInTheDocument());
  });

  it("shows the exercise summary with a recommendation that can be accepted or rejected", async () => {
    const { user, w } = await setup();
    const bench = card("Press de banca con barra");
    for (const n of [1, 2]) {
      const row = setRow(bench, n);
      const reps = within(row).getByLabelText("Reps");
      await user.clear(reps);
      await user.type(reps, "10");
      await user.type(within(row).getByLabelText("RIR"), "2");
      await user.click(within(row).getByRole("button", { name: `Completar serie ${n}` }));
      await waitFor(() => expect(within(setRow(bench, n)).queryByRole("button", { name: `Completar serie ${n}` })).not.toBeInTheDocument());
    }
    const summary = await screen.findByRole("region", { name: "Resumen de Press de banca con barra" });
    expect(within(summary).getByText("60 kg × 8")).toBeInTheDocument();
    expect(within(summary).getByText("60 kg × 10")).toBeInTheDocument();
    expect(within(summary).getByText("62,5 kg × 6, 6")).toBeInTheDocument();
    expect(within(summary).getByText(/Subimos 2,5 kg/)).toBeInTheDocument();
    expect(within(summary).getByText(/Sin 1RM estimado: Más de 10 repeticiones/)).toBeInTheDocument();
    await user.click(within(summary).getByRole("button", { name: "Aceptar" }));
    await waitFor(() => expect(within(summary).getByRole("status")).toHaveTextContent("Objetivo aceptado: 62,5 kg × 6, 6"));
    expect(w.state.targets["barbell-bench-press"]).toEqual({ load_kg: 62.5, reps_target: [6, 6] });
    await user.click(within(summary).getByRole("button", { name: "Rechazar" }));
    await waitFor(() => expect(within(summary).getByRole("status")).toHaveTextContent("Recomendación rechazada"));
    expect(w.state.targets["barbell-bench-press"]).toBeUndefined();
  });

  it("adds and deletes draft sets, skips and reorders exercises", async () => {
    const { user, w } = await setup();
    const bench = card("Press de banca con barra");
    await user.click(within(bench).getByRole("button", { name: "Añadir serie" }));
    await waitFor(() => expect(setRow(card("Press de banca con barra"), 3)).toBeInTheDocument());
    await user.click(within(setRow(card("Press de banca con barra"), 3)).getByRole("button", { name: "Eliminar serie 3" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.sets).toHaveLength(2));

    await user.click(screen.getByRole("button", { name: "Bajar Press de banca con barra" }));
    await waitFor(() => expect(w.state.session!.exercises.map((e) => e.exercise_id)).toEqual(["pull-up", "barbell-bench-press"]));

    const pull = card("Dominada prona");
    await user.click(within(pull).getByRole("button", { name: /^Dominada prona/ }));
    await user.click(within(pull).getByRole("button", { name: "Saltar ejercicio" }));
    await waitFor(() => expect(within(card("Dominada prona")).getByText("Saltado")).toBeInTheDocument());
  });

  it("substitutes an exercise with one of the same pattern and adds an improvised one", async () => {
    const { user, w } = await setup();
    const bench = card("Press de banca con barra");
    await user.click(within(bench).getByRole("button", { name: "Cambiar ejercicio" }));
    await user.selectOptions(await within(bench).findByLabelText("Sustituir por"), "dumbbell-bench-press");
    await user.click(within(bench).getByRole("button", { name: "Cambiar" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.exercise_id).toBe("dumbbell-bench-press"));
    expect(card("Press de banca con mancuernas")).toHaveTextContent("Sustituido");

    await user.click(screen.getByRole("button", { name: "Añadir ejercicio improvisado" }));
    const form = screen.getByRole("form", { name: "Añadir ejercicio improvisado" });
    await user.type(within(form).getByLabelText("Buscar"), "martillo");
    await user.selectOptions(within(form).getByLabelText("Ejercicio"), "hammer-curl");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    await waitFor(() => expect(card("Curl martillo")).toHaveTextContent("Improvisado"));
  });

  it("asks before finishing with draft sets and discards them", async () => {
    const { user, w, onClosed } = await setup();
    const bench = card("Press de banca con barra");
    await user.click(within(setRow(bench, 1)).getByRole("button", { name: "Completar serie 1" }));
    await user.click(screen.getByRole("button", { name: "Finalizar entrenamiento" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Confirmar finalizar" });
    expect(dialog).toHaveTextContent("Quedan 3 series sin completar");
    await user.click(within(dialog).getByRole("button", { name: "Finalizar" }));
    await waitFor(() => expect(onClosed).toHaveBeenCalled());
    expect(w.state.closed[0]).toMatchObject({ status: "completed" });
    expect(w.state.closed[0]!.exercises.flatMap((e) => e.sets)).toHaveLength(1);
  });

  it("cancels the session keeping the completed sets", async () => {
    const { user, w, onClosed } = await setup();
    await user.click(within(setRow(card("Press de banca con barra"), 1)).getByRole("button", { name: "Completar serie 1" }));
    await user.click(screen.getByRole("button", { name: "Cancelar sesión" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Confirmar cancelar" });
    await user.click(within(dialog).getByRole("button", { name: "Cancelar sesión" }));
    await waitFor(() => expect(onClosed).toHaveBeenCalled());
    expect(w.state.closed[0]).toMatchObject({ status: "cancelled" });
    expect(w.state.closed[0]!.exercises.flatMap((e) => e.sets)).toHaveLength(1);
  });

  it("switches the weight unit to lb while storing kg", async () => {
    const { user, w } = await setup();
    await user.click(screen.getByRole("button", { name: "lb" }));
    const row = await waitFor(() => setRow(card("Press de banca con barra"), 1));
    await waitFor(() => expect(within(row).getByLabelText("Peso (lb)")).toHaveValue("132,5"));
    await user.click(within(setRow(card("Press de banca con barra"), 1)).getByRole("button", { name: "Completar serie 1" }));
    await waitFor(() => expect(w.state.session!.exercises[0]!.sets[0]!.completed_at).not.toBeNull());
    expect(w.state.session!.exercises[0]!.sets[0]!.values.load_kg).toBeCloseTo(60.1, 1);
  });

  it("shows the referral advice when pain is logged", async () => {
    const { user } = await setup();
    const row = setRow(card("Press de banca con barra"), 1);
    await user.click(within(row).getByRole("button", { name: "Más datos de serie 1" }));
    await user.type(within(row).getByLabelText("Dolor o molestias (0–10)"), "4");
    expect(within(row).getByRole("note")).toHaveTextContent(/profesional/i);
  });

  it("reorders exercises by drag and drop", async () => {
    const { w } = await setup();
    const data = new Map<string, string>();
    const dataTransfer = { setData: (k: string, v: string) => data.set(k, v), getData: (k: string) => data.get(k) ?? "", effectAllowed: "" };
    const from = card("Dominada prona");
    const to = card("Press de banca con barra");
    fireEvent(from, Object.assign(createEvent.dragStart(from), { dataTransfer }));
    fireEvent(to, Object.assign(createEvent.dragOver(to), { dataTransfer }));
    fireEvent(to, Object.assign(createEvent.drop(to), { dataTransfer }));
    await waitFor(() => expect(w.state.session!.exercises.map((e) => e.exercise_id)).toEqual(["pull-up", "barbell-bench-press"]));
  });

  it("accepts an edited recommendation in the chosen unit", async () => {
    const { user, w } = await setup();
    const bench = card("Press de banca con barra");
    for (const n of [1, 2]) {
      await user.click(within(setRow(bench, n)).getByRole("button", { name: `Completar serie ${n}` }));
      await waitFor(() => expect(w.state.session!.exercises[0]!.sets[n - 1]!.completed_at).not.toBeNull());
    }
    const summary = await screen.findByRole("region", { name: "Resumen de Press de banca con barra" });
    await user.click(within(summary).getByRole("button", { name: "Editar" }));
    const form = within(summary).getByRole("form", { name: "Editar objetivo" });
    await user.clear(within(form).getByLabelText("Carga (kg)"));
    await user.type(within(form).getByLabelText("Carga (kg)"), "61,25");
    await user.clear(within(form).getByLabelText("Repeticiones por serie"));
    await user.type(within(form).getByLabelText("Repeticiones por serie"), "9, 9");
    await user.click(within(form).getByRole("button", { name: "Aceptar con cambios" }));
    await waitFor(() => expect(w.state.targets["barbell-bench-press"]).toEqual({ load_kg: 61.25, reps_target: [9, 9] }));
  });

  it("shows the validation error of a set from Rust", async () => {
    const { user } = await setup();
    const row = setRow(card("Press de banca con barra"), 1);
    await user.clear(within(row).getByLabelText("RIR"));
    await user.type(within(row).getByLabelText("RIR"), "12");
    await user.click(within(row).getByRole("button", { name: "Completar serie 1" }));
    expect(await within(row).findByRole("alert")).toHaveTextContent("El RIR debe estar entre 0 y 10.");
  });
});

describe("RestTimerBar", () => {
  const timer: RestTimer = { set_id: 1, workout_exercise_id: 1, started_at: new Date(T0).toISOString(), duration_s: 90 };

  it("derives the remaining time from the completion instant", () => {
    expect(remainingS(timer, T0)).toBe(90);
    expect(remainingS(timer, T0 + 30_500)).toBe(60);
    expect(remainingS(timer, T0 + 200_000)).toBe(0);
  });

  it("counts down with the clock and announces the end", () => {
    vi.useFakeTimers();
    let now = T0 + 85_000;
    render(<RestTimerBar timer={timer} exerciseName="Press" now={() => now} onAdjust={() => {}} onSkip={() => {}} />);
    expect(screen.getByRole("timer")).toHaveTextContent("0:05");
    now += 6_000;
    act(() => vi.advanceTimersByTime(1000));
    expect(screen.getByRole("timer")).toHaveTextContent("Descanso terminado");
    fireEvent.click(screen.getByRole("button", { name: "Cerrar" }));
  });
});
