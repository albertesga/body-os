import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend } from "../../test/fixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { HistoryScreen } from "./HistoryScreen";

const SET = { load: 60, unit: "kg" as const, reps: 8, duration_s: null, rir: 2, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false };

/** One finished workout with a bench press set, logged through the fake commands. */
function withLoggedWorkout() {
  const w = mockWorkoutState();
  const h = w.handlers;
  h.start_workout!({ input: { type: "routine", routine_id: 1 }, today: "2026-12-08" });
  const setId = w.state.session!.exercises[0]!.sets[0]!.id;
  h.complete_workout_set!({ setId, input: SET });
  h.finish_workout!({ confirmed: true });
  return w;
}

describe("HistoryScreen", () => {
  it("lists logged workouts with their routine version and opens a read-only detail", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    const item = await screen.findByText("Workout A");
    const li = item.closest("li")!;
    expect(li).toHaveTextContent("v2");
    expect(li).toHaveTextContent("1 series");
    expect(li).toHaveTextContent("Press de banca con barra");
    await user.click(within(li).getByRole("button", { name: /^Ver Workout A/ }));
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    expect(within(detail).getByRole("heading", { name: "Workout A · versión 2" })).toBeInTheDocument();
    expect(within(detail).getByText(/solo lectura/)).toBeInTheDocument();
    expect(within(detail).queryByRole("button", { name: /Completar/ })).not.toBeInTheDocument();
    expect(within(detail).getByLabelText("Peso (kg)")).toHaveAttribute("readonly");
  });

  it("filters by exercise", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    await screen.findByText("Workout A");
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "hammer-curl");
    await waitFor(() => expect(screen.getByText(/Todavía no hay entrenamientos registrados/)).toBeInTheDocument());
  });

  it("opens the workout given by the calendar", async () => {
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" initialWorkoutId={w.state.closed[0]!.id} />);
    expect(await screen.findByRole("region", { name: "Detalle del entrenamiento" })).toBeInTheDocument();
  });

  it("shows exercise progress as an estimate and does not claim an improvement without enough sessions", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    await user.click(screen.getByRole("button", { name: "Progreso" }));
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "barbell-bench-press");
    const table = await screen.findByRole("table", { name: "Sesiones del ejercicio" });
    expect(within(table).getAllByRole("row")).toHaveLength(5);
    expect(within(table).getByText("Más de 10 repeticiones: estimación poco fiable")).toBeInTheDocument();
    expect(within(table).getByText("≈ 80 kg")).toBeInTheDocument();
    expect(screen.getByRole("figure")).toBeInTheDocument();
    expect(screen.getAllByText(/estimación/i).length).toBeGreaterThan(0);
    await user.click(screen.getByRole("button", { name: "Comparar" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Dentro de la variabilidad normal o sin datos suficientes");
  });
});

describe("niceStep", () => {
  it("rounds the tick step to 1, 2, 2.5 or 5 × 10^k", async () => {
    const { niceStep } = await import("./ProgressChart");
    expect(niceStep(7)).toBe(10);
    expect(niceStep(2.2)).toBe(2.5);
    expect(niceStep(0.3)).toBe(0.5);
    expect(niceStep(40)).toBe(50);
  });
});
