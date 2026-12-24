import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { Exercise } from "../../ipc/bindings/Exercise";
import type { ExerciseMark } from "../../ipc/bindings/ExerciseMark";
import type { WeightUnit } from "../../ipc/bindings/WeightUnit";
import { EXERCISES, mockBackend, PROFILE } from "../../test/fixtures";
import { mockMarks, SAMPLE_WORKOUTS } from "../../test/marksFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { ExerciseEvolution } from "./ExerciseEvolution";
import { markText } from "./labels";
import { MarkLayer } from "./MarkLayer";

const BY_ID = new Map<string, Exercise>(EXERCISES.exercises.map((e) => [e.id, e]));
const TODAY = "2026-12-10";
const mark = (id: number, on: string, load_kg: number | null, reps: number): ExerciseMark => ({
  id, exercise_id: "barbell-bench-press", performed_at: `${on}T11:00:00Z`, performed_on: on, load_kg, reps, duration_s: null, rir: null,
});

function backend(o: Parameters<typeof mockMarks>[0] = {}, unit: WeightUnit = "kg") {
  const m = mockMarks(o);
  const b = mockBackend(
    { profile: PROFILE },
    { ...mockPlanState({ withPlan: true, today: TODAY }).handlers, ...m.handlers, get_training_settings: () => ({ weight_unit: unit, equipment_increments: [] }) },
  );
  const saved = () => b.callsTo("save_exercise_mark").map((c) => c.args as { markId: number | null; input: Record<string, unknown> });
  return { ...m, saved };
}

function layer(props: { exerciseId?: string } = {}) {
  const on = { onSaved: vi.fn(), onClose: vi.fn() };
  render(<MarkLayer byId={BY_ID} today={TODAY} {...props} {...on} />);
  return { user: userEvent.setup(), on };
}

describe("MarkLayer", () => {
  it("writes a mark down with taps: exercise of the plan, kilos and repetitions", async () => {
    const { saved } = backend();
    const { user, on } = layer();
    const mine = await screen.findByRole("list", { name: "Los de tus rutinas" });
    await user.click(within(mine).getByRole("button", { name: "Press de banca con barra" }));
    const load = await screen.findByLabelText("kg");
    await user.type(load, "77,5");
    await user.click(screen.getByRole("button", { name: "Añadir 2,5 kg" }));
    for (let i = 0; i < 5; i++) await user.click(screen.getByRole("button", { name: "Añadir 1 repetición" }));
    await user.click(screen.getByRole("button", { name: "2" }));
    expect(screen.getByText(/No hace falta probar tu máximo/)).toBeVisible();
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    await waitFor(() => expect(on.onSaved).toHaveBeenCalled());
    expect(saved()[0]).toMatchObject({
      markId: null,
      input: { exercise_id: "barbell-bench-press", load: 80, unit: "kg", reps: 5, duration_s: null, rir: 2, performed_on: TODAY },
    });
  });

  it("asks for seconds when the exercise goes by time", async () => {
    const { saved } = backend();
    const { user, on } = layer({ exerciseId: "front-plank" });
    await user.type(await screen.findByLabelText("segundos"), "60");
    expect(screen.queryByLabelText("repeticiones")).not.toBeInTheDocument();
    expect(screen.queryByText(/Cuántas más podrías/)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Añadir 5 segundos" }));
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    await waitFor(() => expect(on.onSaved).toHaveBeenCalled());
    expect(saved()[0]!.input).toMatchObject({ duration_s: 65, reps: null, load: null, rir: null });
  });

  it("keeps the added load of bodyweight exercises optional", async () => {
    const { saved } = backend();
    const { user, on } = layer({ exerciseId: "pull-up" });
    await user.type(await screen.findByLabelText("repeticiones"), "5");
    expect(screen.queryByLabelText("kg añadidos")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Lo hice con peso añadido" }));
    await user.type(screen.getByLabelText("kg añadidos"), "20");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    await waitFor(() => expect(on.onSaved).toHaveBeenCalled());
    expect(saved()[0]!.input).toMatchObject({ load: 20, reps: 5 });
  });

  it("starts from the best mark, never from more, and says what is wrong", async () => {
    backend({ workouts: SAMPLE_WORKOUTS });
    const { user, on } = layer({ exerciseId: "barbell-bench-press" });
    expect(await screen.findByLabelText("kg")).toHaveValue("65");
    expect(screen.getByLabelText("repeticiones")).toHaveValue("7");
    expect(screen.getByText("65 kg × 7")).toBeInTheDocument();
    await user.clear(screen.getByLabelText("kg"));
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe el peso.");
    await user.type(screen.getByLabelText("kg"), "ochenta");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Escribe un número válido.");
    expect(on.onSaved).not.toHaveBeenCalled();
  });

  it("sends pounds as pounds and an older day at noon", async () => {
    const { saved } = backend({}, "lb");
    const { user, on } = layer({ exerciseId: "barbell-bench-press" });
    await user.type(await screen.findByLabelText("lb"), "175");
    await user.type(screen.getByLabelText("repeticiones"), "5");
    const day = screen.getByLabelText("¿Cuándo?");
    expect(day).toHaveAttribute("max", TODAY);
    await user.clear(day);
    await user.type(day, "2026-11-02");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    await waitFor(() => expect(on.onSaved).toHaveBeenCalled());
    const { input } = saved()[0]!;
    expect(input).toMatchObject({ load: 175, unit: "lb", performed_on: "2026-11-02" });
    expect(new Date(input.performed_at as string).getHours()).toBe(12);
  });
});

describe("MarkLayer in pounds", () => {
  it("never proposes more than the best mark nor moves the load that was not touched", async () => {
    // 82.5 kg are 181.88 lb: shown as 181.5, never as 182.
    const { saved } = backend({ marks: [mark(1, "2026-12-01", 82.5, 5)] }, "lb");
    const { user, on } = layer({ exerciseId: "barbell-bench-press" });
    expect(await screen.findByLabelText("lb")).toHaveValue("181,5");
    await user.click(screen.getByRole("button", { name: "Añadir 1 repetición" }));
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    await waitFor(() => expect(on.onSaved).toHaveBeenCalled());
    expect(saved()[0]!.input).toMatchObject({ load: 82.5, unit: "kg", reps: 6 });
  });
});

describe("ExerciseEvolution", () => {
  const bench = BY_ID.get("barbell-bench-press")!;
  const evolution = (exercise = bench) => {
    render(<ExerciseEvolution exercise={exercise} byId={BY_ID} today={TODAY} />);
    return userEvent.setup();
  };

  it("without records offers the first mark and draws nothing", async () => {
    backend();
    evolution();
    expect(await screen.findByText("Aún no tienes ninguna.")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Apuntar tu primera marca" })).toBeInTheDocument();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });

  it("joins workouts and marks in one chart and tells them apart", async () => {
    backend({ workouts: SAMPLE_WORKOUTS, marks: [mark(1, "2026-12-09", 70, 5)] });
    evolution();
    expect(await screen.findByText("70 kg × 5", { selector: ".display" })).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /Gráfico de progreso con 5 registros: carga y 1rm estimado/ })).toBeInTheDocument();
    expect(screen.getByText("Marca apuntada")).toBeInTheDocument();
    expect(screen.getByText("≈ 80 kg")).toBeInTheDocument();
  });

  it("draws seconds, and the added load apart from the repetitions", async () => {
    backend({ workouts: { "front-plank": [["2026-11-20T17:00:00Z", null, 45], ["2026-11-27T17:00:00Z", null, 90]], ...SAMPLE_WORKOUTS }, marks: [{ ...mark(1, "2026-12-06", 15, 5), exercise_id: "pull-up" }, { ...mark(2, "2026-12-09", 20, 5), exercise_id: "pull-up" }] });
    const { unmount } = render(<ExerciseEvolution exercise={BY_ID.get("front-plank")!} byId={BY_ID} today={TODAY} />);
    expect(await screen.findByText("1 min 30 s")).toBeInTheDocument();
    expect(screen.getByRole("img", { name: /segundos de la mejor serie/ })).toBeInTheDocument();
    unmount();
    evolution(BY_ID.get("pull-up")!);
    expect(await screen.findByRole("img", { name: /repeticiones de la mejor serie/ })).toBeInTheDocument();
    // Five repetitions with 20 kg are not a drop from nine without them.
    const points = (name: RegExp) => screen.getByRole("img", { name }).querySelectorAll("g > circle").length;
    expect([points(/repeticiones de la mejor serie/), points(/peso añadido/)]).toEqual([3, 2]);
    expect(screen.getByText(/Con más peso añadido/)).toHaveTextContent("5 reps con 20 kg");
  });

  it("corrects a mark keeping its day, and removes one that can come back", async () => {
    const { state, saved } = backend({ marks: [mark(1, "2026-12-01", 800, 5), mark(2, "2026-12-08", 75, 5)] });
    const user = evolution();
    await user.click(await screen.findByRole("button", { name: /^Corregir 800 kg × 5/ }));
    const load = await screen.findByLabelText("kg");
    await user.clear(load);
    await user.type(load, "80");
    await user.click(screen.getByRole("button", { name: "Guardar marca" }));
    expect(await screen.findByRole("button", { name: /^Corregir 80 kg × 5/ })).toBeInTheDocument();
    expect(saved()[0]).toMatchObject({ markId: 1, input: { load: 80, performed_at: "2026-12-01T11:00:00Z", performed_on: "2026-12-01" } });

    await user.click(screen.getByRole("button", { name: /^Quitar 75 kg × 5/ }));
    const notice = await screen.findByText(/Has quitado 75 kg × 5/);
    expect(notice).toHaveFocus();
    expect(state.marks).toHaveLength(1);
    await user.click(within(notice).getByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("button", { name: /^Quitar 75 kg × 5/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Apuntar otra marca" })).toHaveFocus();
    expect(state.marks.find((m) => m.load_kg === 75)).toMatchObject({ performed_on: "2026-12-08", reps: 5 });
  });
});

describe("markText", () => {
  it("says each kind of mark the way it is spoken", () => {
    const v = { load_kg: null, reps: null, duration_s: null };
    expect(markText("load", { ...v, load_kg: 82.5, reps: 5 }, "kg")).toBe("82,5 kg × 5");
    expect(markText("reps", { ...v, reps: 1 }, "kg")).toBe("1 rep");
    expect(markText("reps", { ...v, reps: 5, load_kg: 20 }, "kg")).toBe("5 reps con 20 kg");
    expect(markText("duration", { ...v, duration_s: 45 }, "kg")).toBe("45 s");
    expect(markText("duration", { ...v, duration_s: 120 }, "kg")).toBe("2 min");
  });
});
