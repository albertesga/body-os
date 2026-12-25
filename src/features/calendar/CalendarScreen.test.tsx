import { createEvent, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { EXERCISES, PROFILE, mockBackend } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { CalendarScreen } from "./CalendarScreen";

const BY_ID = new Map(EXERCISES.exercises.map((e) => [e.id, e]));

async function setup() {
  const user = userEvent.setup();
  const plan = mockPlanState({ withPlan: true, today: "2026-12-08" });
  const backend = mockBackend({ profile: PROFILE }, plan.handlers);
  render(<CalendarScreen today="2026-12-08" byId={BY_ID} />);
  await screen.findByText(/La próxima es/);
  return { user, plan, backend };
}

const day = (label: string) => screen.getByRole("region", { name: label });

function drag(from: HTMLElement, to: HTMLElement) {
  const data = new Map<string, string>();
  const dataTransfer = { setData: (k: string, v: string) => data.set(k, v), getData: (k: string) => data.get(k) ?? "", effectAllowed: "" };
  fireEvent(from, Object.assign(createEvent.dragStart(from), { dataTransfer }));
  fireEvent(to, Object.assign(createEvent.dragOver(to), { dataTransfer }));
  fireEvent(to, Object.assign(createEvent.drop(to), { dataTransfer }));
}

describe("CalendarScreen", () => {
  it("shows the week with the two strength sessions, free days and the next session", async () => {
    await setup();
    expect(screen.getByText("La próxima es la sesión B, el jueves 10.")).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("2 sesiones de fuerza");
    expect(within(day("lunes 7")).getByText("Sesión A")).toBeInTheDocument();
    expect(within(day("martes 8")).getByText("Libre")).toBeInTheDocument();
  });

  it("stays on the last week asked for when an earlier answer arrives late", async () => {
    const user = userEvent.setup();
    const plan = mockPlanState({ withPlan: true, today: "2026-12-08" });
    const waiting = new Map<string, () => void>();
    const answer = plan.handlers.get_calendar!;
    mockBackend({ profile: PROFILE }, {
      ...plan.handlers,
      get_calendar: (a) => (a.from === "2026-12-07" ? answer(a) : new Promise((done) => waiting.set(a.from as string, () => done(answer(a))))),
    });
    render(<CalendarScreen today="2026-12-08" byId={BY_ID} />);
    await screen.findByText(/La próxima es/);
    const next = screen.getByRole("button", { name: /siguiente/i });
    await user.click(next);
    await user.click(next);
    await waitFor(() => expect(waiting.size).toBe(2));
    waiting.get("2026-12-21")!();
    expect(await within(await screen.findByRole("region", { name: "lunes 21" })).findByText("Sesión A")).toBeInTheDocument();
    waiting.get("2026-12-14")!();
    await new Promise((r) => setTimeout(r, 20));
    expect(within(day("lunes 21")).getByText("Sesión A")).toBeInTheDocument();
  });

  it("adds padel to a day with two taps, and removes it with one", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Añadir al miércoles 9" }));
    const layer = screen.getByRole("dialog", { name: "Añadir al miércoles 9" });
    await user.click(within(layer).getByRole("button", { name: "Pádel" }));
    const card = await within(day("miércoles 9")).findByRole("listitem", { name: /Pádel/ });
    expect(card).toHaveTextContent("90 min");
    expect(plan.state.entries.find((e) => e.title === "Pádel")).toMatchObject({ kind: "sport", planned_duration_s: 5400, date: "2026-12-09" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    await user.click(within(card).getByRole("button", { name: "Quitar Pádel del miércoles 9" }));
    await waitFor(() => expect(within(day("miércoles 9")).getByText("Libre")).toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Añadir al miércoles 9" })).toHaveFocus();
  });

  it("adds one of my routines, or any other activity with its length", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Añadir al martes 8" }));
    await user.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Sesión B" }));
    await within(day("martes 8")).findByRole("listitem", { name: /Sesión B/ });
    await user.click(screen.getByRole("button", { name: "Añadir al martes 8" }));
    const form = within(screen.getByRole("dialog")).getByRole("form", { name: "Otra actividad" });
    await user.clear(within(form).getByLabelText("Nombre"));
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    expect(await within(screen.getByRole("dialog")).findByRole("alert")).toHaveTextContent("El título debe tener");
    await user.type(within(form).getByLabelText("Nombre"), "Yoga");
    await user.selectOptions(within(form).getByLabelText("Tipo"), "mobility");
    await user.clear(within(form).getByLabelText("Minutos"));
    await user.type(within(form).getByLabelText("Minutos"), "45");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    await within(day("martes 8")).findByRole("listitem", { name: /Yoga/ });
    expect(plan.state.entries.find((e) => e.title === "Yoga")).toMatchObject({ kind: "mobility", planned_duration_s: 2700 });
  });

  it("moves a session by drag and drop", async () => {
    const { plan } = await setup();
    const b = within(day("jueves 10")).getByRole("listitem", { name: /Sesión B/ });
    drag(b, day("viernes 11"));
    await waitFor(() => expect(within(day("viernes 11")).getByText("Sesión B")).toBeInTheDocument());
    expect(within(day("jueves 10")).getByText("Libre")).toBeInTheDocument();
    expect(plan.state.entries.find((e) => e.title === "Workout B" && e.date === "2026-12-11")?.moved_manually).toBe(true);
  });

  it("moves a session with the keyboard and a date field", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Mover Sesión B" }));
    const input = screen.getByLabelText("Nueva fecha");
    await user.clear(input);
    await user.type(input, "2026-12-11");
    await user.click(screen.getByRole("button", { name: "Mover aquí" }));
    await waitFor(() => expect(within(day("viernes 11")).getByText("Sesión B")).toBeInTheDocument());
  });

  it("asks before leaving the week below two strength sessions and never blocks", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Omitir Sesión A" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Confirmar cambio" });
    expect(dialog).toHaveTextContent("menos de 2 sesiones");
    expect(plan.state.entries.find((e) => e.date === "2026-12-07")!.status).toBe("pending");
    await user.click(within(dialog).getByRole("button", { name: "Hacerlo igualmente" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("1 sesión de fuerza"));
    expect(screen.getByRole("status")).toHaveTextContent("Por debajo del mínimo recomendado de 2");
  });

  it("offers moving the session to another day instead of skipping it", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Omitir Sesión A" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Confirmar cambio" });
    const form = within(dialog).getByRole("form", { name: "Mover a otro día" });
    const date = within(form).getByLabelText("Otro día");
    expect(date).toHaveValue("2026-12-08");
    await user.click(within(form).getByRole("button", { name: "Moverla a ese día" }));
    await waitFor(() => expect(within(day("martes 8")).getByText("Sesión A")).toBeInTheDocument());
    const a = plan.state.entries.find((e) => e.title === "Workout A" && e.date === "2026-12-08")!;
    expect(a).toMatchObject({ status: "pending", moved_manually: true });
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
  });

  it("sets the typical week, saving each change at once", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Semana tipo" }));
    expect(screen.getByRole("heading", { name: "Tu semana tipo" })).toBeInTheDocument();
    expect(screen.getByRole("status")).toHaveTextContent("2 sesiones de fuerza a la semana");
    for (const [d, all] of [["martes", "martes"], ["sábado", "sábados"]] as const) {
      await user.click(screen.getByRole("button", { name: `Añadir al ${d}` }));
      await user.click(within(screen.getByRole("dialog", { name: `Añadir a todos los ${all}` })).getByRole("button", { name: "Pádel" }));
      await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    }
    expect(within(await screen.findByRole("region", { name: "Sábado" })).getByText("Pádel")).toBeInTheDocument();
    expect(plan.state.pattern.filter((s) => s.title === "Pádel").map((s) => [s.weekday, s.duration_s])).toEqual([["tuesday", 5400], ["saturday", 5400]]);
    // One session of strength less: it warns, it does not stop.
    await user.click(screen.getByRole("button", { name: "Quitar Sesión A del lunes" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("Por debajo del mínimo recomendado de 2"));
    expect(screen.getByText("Sin día fijo: Sesión A. Pulsa + en el día que quieras.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Semana a semana" }));
    expect(await within(day("martes 8")).findByText("Pádel")).toBeInTheDocument();
  });

  it("keeps both changes when they are made faster than they are saved", async () => {
    const { user, plan, backend } = await setup();
    await user.click(screen.getByRole("button", { name: "Semana tipo" }));
    for (const name of ["Quitar Sesión A del lunes", "Quitar Sesión B del jueves"]) fireEvent.click(screen.getByRole("button", { name }));
    await waitFor(() => expect(backend.callsTo("save_weekly_pattern")).toHaveLength(2));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("0 sesiones"));
    expect(plan.state.pattern).toEqual([]);
  });

  it("moves an activity of the typical week to another weekday", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Semana tipo" }));
    drag(within(day("Jueves")).getByRole("listitem", { name: "Sesión B" }), day("Viernes"));
    await waitFor(() => expect(within(day("Viernes")).getByText("Sesión B")).toBeInTheDocument());
    expect(plan.state.pattern.map((s) => s.weekday).sort()).toEqual(["friday", "monday"]);
  });

  it("changes the exercises of one day only and goes back to the routine", async () => {
    const { user, plan, backend } = await setup();
    const b = plan.state.entries.find((e) => e.title === "Workout B" && e.date === "2026-12-10")!;
    await user.click(screen.getByRole("button", { name: "Cambiar los ejercicios de Sesión B" }));
    const layer = screen.getByRole("dialog", { name: "Sesión B, jueves 10" });
    const removed = within(layer).getAllByRole("button", { name: /^Quitar / })[0]!;
    await user.click(removed);
    await user.click(within(layer).getByRole("button", { name: "Guardar solo este día" }));
    const card = await screen.findByRole("listitem", { name: /Sesión B/ });
    await waitFor(() => expect(card).toHaveTextContent("Cambiada solo este día"));
    expect(plan.state.changed.get(b.id)).toHaveLength(plan.state.routines[1]!.versions[0]!.items.length - 1);
    expect(backend.callsTo("save_routine_version")).toHaveLength(0);
    await user.click(within(card).getByRole("button", { name: "Volver a la rutina en Sesión B" }));
    await waitFor(() => expect(card).not.toHaveTextContent("Cambiada solo este día"));
  });

  it("changes the routine for good from the week", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Cambiar los ejercicios de Sesión B" }));
    const layer = screen.getByRole("dialog", { name: "Sesión B, jueves 10" });
    await user.click(within(layer).getAllByRole("button", { name: /^Quitar / })[0]!);
    await user.click(within(layer).getByRole("button", { name: "Cambiar la rutina siempre" }));
    await waitFor(() => expect(plan.state.routines[1]!.versions).toHaveLength(2));
    expect(plan.state.routines[1]!.versions[1]!.name).toBe("Workout B");
    expect(plan.state.changed.size).toBe(0);
  });

  it("marks a session completed and counts it", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Marcar Sesión A como hecha" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("1 hecha"));
    expect(screen.queryByRole("button", { name: "Mover Sesión A" })).not.toBeInTheDocument();
  });

  it("switches to the month view with weekly counters", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Mes" }));
    expect(await screen.findByRole("heading", { name: "Diciembre 2026" })).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Sesiones de fuerza por semana" })).toHaveTextContent("Semana del 7: fuerza 2/2");
  });

  it("starts a pending strength session and links logged ones", async () => {
    const user = userEvent.setup();
    const plan = mockPlanState({ withPlan: true, today: "2026-12-08" });
    const a = plan.state.entries.find((e) => e.title === "Workout A" && e.date === "2026-12-07")!;
    const b = plan.state.entries.find((e) => e.title === "Workout B" && e.date === "2026-12-10")!;
    a.status = "completed";
    const getCalendar = plan.handlers.get_calendar!;
    mockBackend({ profile: PROFILE }, {
      ...plan.handlers,
      get_calendar: (args) => ({
        ...(getCalendar(args) as object),
        workouts: [{ entry_id: a.id, workout_id: 42, partial: false }, { entry_id: b.id, workout_id: null, partial: true }],
      }),
    });
    const started: number[] = [];
    const opened: number[] = [];
    render(<CalendarScreen today="2026-12-08" onStartWorkout={(id) => started.push(id)} onOpenWorkout={(id) => opened.push(id)} />);
    await screen.findByText(/La próxima es/);
    const done = within(day("lunes 7")).getByRole("listitem", { name: /Sesión A/ });
    expect(within(done).queryByRole("button", { name: /Reabrir/ })).not.toBeInTheDocument();
    expect(within(done).queryByRole("button", { name: /Quitar/ })).not.toBeInTheDocument();
    await user.click(within(done).getByRole("button", { name: "Ver registro de Sesión A" }));
    expect(opened).toEqual([42]);
    const partial = within(day("jueves 10")).getByRole("listitem", { name: /Sesión B/ });
    expect(partial).toHaveTextContent("Registro parcial");
    await user.click(within(partial).getByRole("button", { name: "Empezar Sesión B del jueves 10" }));
    expect(started).toEqual([b.id]);
  });
});

describe("CalendarScreen with the week planner", () => {
  it("shows the hour of a session, which follows it to another day", async () => {
    const user = userEvent.setup();
    const plan = mockPlanState({ withPlan: true, today: "2026-12-08" });
    const b = plan.state.entries.find((e) => e.date === "2026-12-10")!;
    const week = mockWeekState(plan, [{ date: b.date, start_min: 1080, theme_id: 1, title: null, calendar_entry_id: b.id }]);
    mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers });
    render(<CalendarScreen today="2026-12-08" />);
    expect(await within(day("jueves 10")).findByText(/^18:00/)).toBeInTheDocument();
    expect(within(day("lunes 7")).queryByText(/18:00/)).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Mover Sesión B" }));
    fireEvent.change(screen.getByLabelText("Nueva fecha"), { target: { value: "2026-12-11" } });
    await user.click(screen.getByRole("button", { name: "Mover aquí" }));
    expect(await within(day("viernes 11")).findByText(/^18:00/)).toBeInTheDocument();
  });
});
