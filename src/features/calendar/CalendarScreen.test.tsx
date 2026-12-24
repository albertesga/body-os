import { createEvent, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { PROFILE, mockBackend } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { CalendarScreen } from "./CalendarScreen";

async function setup() {
  const user = userEvent.setup();
  const plan = mockPlanState({ withPlan: true, today: "2026-12-08" });
  const backend = mockBackend({ profile: PROFILE }, plan.handlers);
  render(<CalendarScreen today="2026-12-08" />);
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

  it("adds padel and shows it on its day", async () => {
    const { user, plan } = await setup();
    const form = screen.getByRole("form", { name: "Añadir actividad" });
    const date = within(form).getByLabelText("Fecha");
    await user.clear(date);
    await user.type(date, "2026-12-09");
    await user.click(within(form).getByRole("button", { name: "Añadir" }));
    await waitFor(() => expect(within(day("miércoles 9")).getByText("Pádel")).toBeInTheDocument());
    expect(plan.state.entries.find((e) => e.title === "Pádel")).toMatchObject({ kind: "sport", planned_duration_s: 5400 });
    expect(within(day("miércoles 9")).getByRole("listitem", { name: /Pádel/ })).toHaveTextContent("90 min");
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
    await user.click(screen.getByRole("button", { name: "Mover Fuerza: Sesión B" }));
    const input = screen.getByLabelText("Nueva fecha");
    await user.clear(input);
    await user.type(input, "2026-12-11");
    await user.click(screen.getByRole("button", { name: "Mover aquí" }));
    await waitFor(() => expect(within(day("viernes 11")).getByText("Sesión B")).toBeInTheDocument());
  });

  it("asks before leaving the week below two strength sessions and never blocks", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Omitir Fuerza: Sesión A" }));
    const dialog = await screen.findByRole("alertdialog", { name: "Confirmar cambio" });
    expect(dialog).toHaveTextContent("menos de 2 sesiones");
    expect(plan.state.entries.find((e) => e.date === "2026-12-07")!.status).toBe("pending");
    await user.click(within(dialog).getByRole("button", { name: "Hacerlo igualmente" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("1 sesión de fuerza"));
    expect(screen.getByRole("status")).toHaveTextContent("Por debajo del mínimo recomendado de 2");
  });

  it("offers moving the session to another day instead of skipping it", async () => {
    const { user, plan } = await setup();
    await user.click(screen.getByRole("button", { name: "Omitir Fuerza: Sesión A" }));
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

  it("edits the weekly pattern with padel and warns below two strength sessions", async () => {
    const { user, backend } = await setup();
    await user.click(screen.getByText("Días fijos de la semana"));
    const rows = () => screen.getAllByRole("button", { name: /Quitar fila/ });
    const before = rows().length;
    await user.click(screen.getByRole("button", { name: "Añadir otro día" }));
    expect(rows()).toHaveLength(before + 1);
    expect(screen.getByLabelText(`Título ${before + 1}`)).toHaveValue("Pádel");
    await user.click(screen.getByRole("button", { name: "Quitar fila 1" }));
    expect(screen.getByText(/el mínimo recomendado es 2/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Guardar días" }));
    expect(await screen.findByText("Días guardados.")).toBeInTheDocument();
    const slots = backend.callsTo("save_weekly_pattern")[0]!.args.slots as { kind: string; title: string | null }[];
    expect(slots.some((s) => s.kind === "sport" && s.title === "Pádel")).toBe(true);
    expect(slots.filter((s) => s.kind === "strength")).toHaveLength(1);
  });

  it("marks a session completed and counts it", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Completar Fuerza: Sesión A" }));
    await waitFor(() => expect(screen.getByRole("status")).toHaveTextContent("1 hecha"));
    expect(screen.queryByRole("button", { name: "Mover Fuerza: Sesión A" })).not.toBeInTheDocument();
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
    expect(within(done).queryByRole("button", { name: /Borrar/ })).not.toBeInTheDocument();
    await user.click(within(done).getByRole("button", { name: "Ver registro de Fuerza: Sesión A" }));
    expect(opened).toEqual([42]);
    const partial = within(day("jueves 10")).getByRole("listitem", { name: /Sesión B/ });
    expect(partial).toHaveTextContent("Registro parcial");
    await user.click(within(partial).getByRole("button", { name: "Empezar Fuerza: Sesión B" }));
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
    await user.click(screen.getByRole("button", { name: "Mover Fuerza: Sesión B" }));
    fireEvent.change(screen.getByLabelText("Nueva fecha"), { target: { value: "2026-12-11" } });
    await user.click(screen.getByRole("button", { name: "Mover aquí" }));
    expect(await within(day("viernes 11")).findByText(/^18:00/)).toBeInTheDocument();
  });
});
