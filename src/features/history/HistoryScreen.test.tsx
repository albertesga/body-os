import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend } from "../../test/fixtures";
import { mockMarks, SAMPLE_WORKOUTS } from "../../test/marksFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { HistoryScreen } from "./HistoryScreen";

const SET = { load: 60, unit: "kg" as const, reps: 8, duration_s: null, rir: 2, rpe: null, rest_s: null, pain: null, note: null, is_warmup: false };

/** One finished workout with a bench press set, logged through the fake commands. */
function withLoggedWorkout(more: Partial<typeof SET> | null = null, values: Partial<typeof SET> = {}) {
  const w = mockWorkoutState();
  const h = w.handlers;
  h.start_workout!({ input: { type: "routine", routine_id: 1 }, today: "2026-12-08" });
  const sets = w.state.session!.exercises[0]!.sets;
  h.complete_workout_set!({ setId: sets[0]!.id, input: { ...SET, ...values } });
  if (more) h.complete_workout_set!({ setId: sets[1]!.id, input: { ...SET, ...more } });
  h.finish_workout!({ confirmed: true });
  return w;
}

describe("HistoryScreen", () => {
  it("lists logged workouts with a drawing and opens what was done at a glance, with every field one click away", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    const item = await screen.findByText("Sesión A");
    const li = item.closest("li")!;
    expect(li).toHaveTextContent("1 serie");
    await waitFor(() => expect(li.querySelector('[data-zone="push"] .art-frame')).toBeInTheDocument());
    expect(li).toHaveTextContent("Press de banca con barra");
    await user.click(within(li).getByRole("button", { name: /^Sesión A/ }));
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    expect(within(detail).getByRole("heading", { name: "Sesión A" })).toBeInTheDocument();
    expect(detail).toHaveTextContent("versión 2 de la rutina");
    const bench = within(detail).getAllByText("Press de banca con barra")[0]!.closest("li")!;
    expect(bench).toHaveTextContent("60 kg × 8");
    expect(bench.querySelector(".art-frame")).toBeInTheDocument();
    expect(within(detail).getByText("Todos los datos").closest("details")).not.toHaveAttribute("open");
    await user.click(within(detail).getByText("Todos los datos"));
    expect(within(detail).getByRole("button", { name: "Editar" })).toBeInTheDocument();
    expect(within(detail).queryByRole("button", { name: /Completar/ })).not.toBeInTheDocument();
    expect(within(detail).getByLabelText("Peso (kg)")).toHaveAttribute("readonly");
  });

  it("puts the sets of an exercise in one line and the RIR of each one in the full data", async () => {
    const w = withLoggedWorkout({ reps: 7, rir: 1 });
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" initialWorkoutId={w.state.closed[0]!.id} />);
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    expect(within(detail).getByText("60 kg × 8, 7")).toBeVisible();
    const rir = within(detail).getAllByLabelText("RIR");
    expect(rir.slice(0, 2).map((x) => (x as HTMLInputElement).value)).toEqual(["2", "1"]);
    expect(rir[0]).not.toBeVisible();
    await userEvent.click(within(detail).getByText("Todos los datos"));
    expect(rir[0]).toBeVisible();
    expect(within(detail).queryByText(/profesional sanitario/)).not.toBeInTheDocument();
  });

  it("shows the health advice of a workout with pain without unfolding anything", async () => {
    const w = withLoggedWorkout(null, { pain: 4 as never });
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" initialWorkoutId={w.state.closed[0]!.id} />);
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    expect(within(detail).getAllByText(/consulta a un profesional sanitario/)[0]).toBeVisible();
  });

  it("filters by exercise", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    await screen.findByText("Sesión A");
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "hammer-curl");
    await waitFor(() => expect(screen.getByText(/Ningún entrenamiento coincide con estos filtros/)).toBeInTheDocument());
  });

  it("brings the next page once, however many times it is asked for", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    const one = w.state.closed[0]!;
    w.state.closed.push(...Array.from({ length: 29 }, (_, i) => ({ ...one, id: 100 + i, title: `Sesión número ${i + 1}` })));
    const list = w.handlers.list_workout_history!;
    mockBackend({}, { ...w.handlers, list_workout_history: (a) => new Promise((done) => setTimeout(() => done(list(a)), 20)) });
    render(<HistoryScreen today="2026-12-10" />);
    await user.dblClick(await screen.findByRole("button", { name: "Cargar más (10)" }));
    expect(await screen.findByText("Sesión número 29")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: /Cargar más/ })).not.toBeInTheDocument());
    expect(screen.getAllByText("Sesión número 25")).toHaveLength(1);
  });

  it("keeps the last filter and the last exercise when an earlier answer arrives late", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    const list = w.handlers.list_workout_history!;
    const progress = w.handlers.get_exercise_progress!;
    const late: (() => void)[] = [];
    const slow = (value: () => unknown) => new Promise((done) => late.push(() => done(value())));
    mockBackend({}, {
      ...w.handlers,
      list_workout_history: (a) => ((a.filter as { exercise_id: string | null }).exercise_id === "hammer-curl" ? slow(() => list(a)) : list(a)),
      get_exercise_progress: (a) => (a.exerciseId === "hammer-curl" ? slow(() => ({ ...(progress({ ...a, exerciseId: "barbell-bench-press" }) as object), points: [] })) : progress(a)),
    });
    render(<HistoryScreen today="2026-12-10" />);
    await screen.findByText("Sesión A");
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "hammer-curl");
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "");
    await waitFor(() => expect(late).toHaveLength(1));
    late[0]!();
    await new Promise((r) => setTimeout(r, 20));
    expect(screen.getByText("Sesión A")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Progreso" }));
    const panel = await screen.findByRole("region", { name: "Progreso por ejercicio" });
    await user.selectOptions(within(panel).getByLabelText("Ejercicio"), "hammer-curl");
    await user.selectOptions(within(panel).getByLabelText("Ejercicio"), "barbell-bench-press");
    const rows = async () => within(await within(panel).findByRole("table", { name: "Registros del ejercicio" })).getAllByRole("row").length;
    const before = await rows();
    expect(before).toBeGreaterThan(1);
    late[1]!();
    await new Promise((r) => setTimeout(r, 20));
    expect(await rows()).toBe(before);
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
    const table = await screen.findByRole("table", { name: "Registros del ejercicio" });
    expect(within(table).getAllByRole("row")).toHaveLength(5);
    expect(within(table).getByText("Más de 10 repeticiones: estimación poco fiable")).toBeInTheDocument();
    expect(within(table).getByText("≈ 80 kg")).toBeInTheDocument();
    expect(screen.getByRole("figure")).toBeInTheDocument();
    expect(screen.getAllByText(/estimación/i).length).toBeGreaterThan(0);
    await user.click(screen.getByRole("button", { name: "Comparar" }));
    expect(await screen.findByRole("status")).toHaveTextContent("Dentro de la variabilidad normal o sin datos suficientes");
  });
});

describe("HistoryScreen: marks and time in the table", () => {
  it("says which rows are marks and shows the seconds of exercises by time", async () => {
    const user = userEvent.setup();
    const w = mockWorkoutState();
    const mark = (id: number, exercise_id: string, load_kg: number | null, reps: number | null, duration_s: number | null) => ({
      id, exercise_id, performed_at: "2026-12-09T11:00:00Z", performed_on: "2026-12-09", load_kg, reps, duration_s, rir: null,
    });
    const marks = mockMarks({ workouts: SAMPLE_WORKOUTS, marks: [mark(1, "barbell-bench-press", 70, 5, null), mark(2, "front-plank", null, null, 90)] });
    mockBackend({}, { ...w.handlers, ...marks.handlers });
    render(<HistoryScreen today="2026-12-10" />);
    await user.click(screen.getByRole("button", { name: "Progreso" }));
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "barbell-bench-press");
    const rows = within(await screen.findByRole("table", { name: "Registros del ejercicio" })).getAllByRole("row");
    expect(rows.filter((r) => r.textContent?.includes("· Marca"))).toHaveLength(1);
    expect(rows.at(-1)).toHaveTextContent(/9\/12\/2026 · Marca70 kg × 5/);
    await user.selectOptions(screen.getByLabelText("Ejercicio"), "front-plank");
    expect(await screen.findByRole("columnheader", { name: "Más tiempo" })).toBeInTheDocument();
    expect(screen.getByRole("cell", { name: "90 s" })).toBeInTheDocument();
    expect(screen.queryByRole("columnheader", { name: "1RM estimado" })).not.toBeInTheDocument();
  });
});

describe("HistoryScreen: edit and delete a record", () => {
  async function openDetail() {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    const item = await screen.findByText("Sesión A");
    await user.click(within(item.closest("li")!).getByRole("button", { name: /^Sesión A/ }));
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    return { user, w, detail };
  }

  it("corrects a load and marks the record as edited", async () => {
    const { user, w, detail } = await openDetail();
    await user.click(within(detail).getByRole("button", { name: "Editar" }));
    const row = within(detail).getByRole("listitem", { name: "Press de banca con barra, serie 1" });
    const load = within(row).getByLabelText("Peso (kg)");
    expect(load).toHaveValue("60");
    await user.clear(load);
    await user.type(load, "6");
    await user.click(within(detail).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(within(detail).queryByRole("form", { name: "Editar entrenamiento" })).not.toBeInTheDocument());
    expect(w.state.closed[0]!.exercises[0]!.sets[0]!.values.load_kg).toBe(6);
    expect(within(detail).getByText(/Editado el/)).toBeInTheDocument();
    await user.click(within(detail).getByRole("button", { name: "← Volver al historial" }));
    expect(within((await screen.findByText("Sesión A")).closest("li")!).getByText("Editado")).toBeInTheDocument();
  });

  it("shows an invalid value on its set and keeps the record unchanged", async () => {
    const { user, w, detail } = await openDetail();
    await user.click(within(detail).getByRole("button", { name: "Editar" }));
    const row = within(detail).getByRole("listitem", { name: "Press de banca con barra, serie 1" });
    const rir = within(row).getByLabelText("RIR");
    await user.clear(rir);
    await user.type(rir, "12");
    await user.click(within(detail).getByRole("button", { name: "Guardar cambios" }));
    expect(await within(row).findByRole("alert")).toHaveTextContent("El RIR debe estar entre 0 y 10.");
    expect(within(row).getByLabelText("RIR")).toHaveAttribute("aria-invalid", "true");
    expect(w.state.closed[0]!.exercises[0]!.sets[0]!.values.rir).toBe(2);
    expect(w.state.closed[0]!.edited_at).toBeNull();
  });

  it("removes an exercise, adds a set and discards without saving", async () => {
    const { user, w, detail } = await openDetail();
    await user.click(within(detail).getByRole("button", { name: "Editar" }));
    await user.click(within(detail).getByRole("button", { name: "Añadir serie a Press de banca con barra" }));
    expect(within(detail).getByRole("listitem", { name: "Press de banca con barra, serie 2" })).toBeInTheDocument();
    const load = within(within(detail).getByRole("listitem", { name: "Press de banca con barra, serie 1" })).getByLabelText("Peso (kg)");
    await user.clear(load);
    await user.type(load, "99");
    await user.click(within(detail).getByRole("button", { name: "Descartar" }));
    expect(within(detail).queryByRole("form", { name: "Editar entrenamiento" })).not.toBeInTheDocument();
    expect(within(detail).getAllByLabelText("Peso (kg)")[0]).toHaveValue("60");
    expect(within(detail).queryByText(/Editado el/)).not.toBeInTheDocument();
    expect(w.state.closed[0]!.exercises[0]!.sets).toHaveLength(1);
    expect(w.state.closed[0]!.edited_at).toBeNull();

    await user.click(within(detail).getByRole("button", { name: "Editar" }));
    // Reopening the editor starts again from the saved values.
    expect(within(within(detail).getByRole("listitem", { name: "Press de banca con barra, serie 1" })).getByLabelText("Peso (kg)")).toHaveValue("60");
    await user.click(within(detail).getByRole("button", { name: "Quitar Press de banca con barra" }));
    await user.click(within(detail).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(w.state.closed[0]!.exercises.some((e) => e.exercise_id === "barbell-bench-press")).toBe(false));
  });

  it("deletes only after confirming", async () => {
    const { user, w, detail } = await openDetail();
    await user.click(within(detail).getByRole("button", { name: "Eliminar" }));
    const dialog = screen.getByRole("alertdialog", { name: "Confirmar eliminar" });
    expect(dialog).toHaveTextContent("Se borrarán 1 serie de 1 ejercicio");
    expect(dialog).toHaveTextContent("Los informes ya generados no cambian");
    await user.click(within(dialog).getByRole("button", { name: "Cancelar" }));
    expect(w.state.closed).toHaveLength(1);
    await user.click(within(detail).getByRole("button", { name: "Eliminar" }));
    await user.click(screen.getByRole("button", { name: "Eliminar entrenamiento" }));
    expect(await screen.findByText(/Todavía no hay entrenamientos registrados/)).toBeInTheDocument();
    expect(w.state.closed).toHaveLength(0);
  });
});

describe("HistoryScreen: change the date of a record", () => {
  it("saves the new start in UTC and lists it", async () => {
    const user = userEvent.setup();
    const w = withLoggedWorkout();
    mockBackend({}, w.handlers);
    render(<HistoryScreen today="2026-12-10" />);
    await user.click(within((await screen.findByText("Sesión A")).closest("li")!).getByRole("button", { name: /^Sesión A/ }));
    const detail = await screen.findByRole("region", { name: "Detalle del entrenamiento" });
    await user.click(within(detail).getByRole("button", { name: "Editar" }));
    const { toLocalInput } = await import("./RecordEditor");
    const start = within(detail).getByLabelText("Inicio");
    await user.clear(start);
    await user.type(start, toLocalInput("2026-12-07T17:00:00Z"));
    const minutes = within(detail).getByLabelText("Duración (min)");
    await user.clear(minutes);
    await user.type(minutes, "60");
    await user.click(within(detail).getByRole("button", { name: "Guardar cambios" }));
    await waitFor(() => expect(w.state.closed[0]!.started_at).toBe("2026-12-07T17:00:00Z"));
    expect(w.state.closed[0]!.duration_s).toBe(3600);
    expect(within(detail).getByText(/1:00:00|60:00/)).toBeInTheDocument();
  });
});

describe("record editor dates", () => {
  it("round-trips local input and UTC without milliseconds", async () => {
    const { toLocalInput, fromLocalInput } = await import("./RecordEditor");
    const local = toLocalInput("2026-12-08T17:00:00Z");
    expect(fromLocalInput(local)).toBe("2026-12-08T17:00:00Z");
    expect(fromLocalInput("")).toBeNull();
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
