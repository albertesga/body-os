import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { WeekScreen } from "./WeekScreen";

/** Handlers a test replaces once the screen is loaded. */
let slow: Record<string, (a: Record<string, unknown>) => unknown> = {};

type Seed = NonNullable<Parameters<typeof mockWeekState>[1]>;

/** Tuesday 8 at 10:20. Sessions A (Monday) and B (Thursday) have no hour. */
async function setup(seed: Seed = [], opts: { withPlan?: boolean; overrides?: Record<string, (a: Record<string, unknown>) => unknown> } = {}) {
  const user = userEvent.setup();
  const plan = mockPlanState({ withPlan: opts.withPlan ?? true, today: "2026-12-08" });
  const week = mockWeekState(plan, seed);
  const calls: string[] = [];
  slow = {};
  const handlers = Object.fromEntries(
    Object.entries({ ...plan.handlers, ...week.handlers, ...opts.overrides }).map(([k, f]) => [k, (a: Record<string, unknown>) => (calls.push(k), (slow[k] ?? f)(a))]),
  );
  mockBackend({ profile: PROFILE }, handlers);
  const onStarted = vi.fn();
  const onCook = vi.fn();
  const onStudy = vi.fn();
  render(<WeekScreen today="2026-12-08" now={() => new Date(2026, 11, 8, 10, 20)} onStarted={onStarted} onCook={onCook} onStudy={onStudy} />);
  await screen.findByRole("heading", { name: "Tiempo de la semana" });
  return { user, plan, week, calls, onStarted, onCook, onStudy };
}

const island = (name: RegExp | string) => screen.getByRole("button", { name });
const english = { date: "2026-12-08", start_min: 1110, duration_min: 90 };

/** The seven columns measure 100 px each, from 06:00 (y = 0) at 1 px per minute. */
function measure() {
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => ({ left: 0, top: 0, width: 700, height: 1080, right: 700, bottom: 1080, x: 0, y: 0, toJSON: () => ({}) }));
}
const at = (day: number, min: number) => ({ clientX: day * 100 + 50, clientY: min - 360, button: 0 });
function drag(el: Element, from: { clientX: number; clientY: number; button: number }, to: { clientX: number; clientY: number }) {
  fireEvent.pointerDown(el, from);
  fireEvent.pointerMove(window, to);
  fireEvent.pointerUp(window, to);
}
afterEach(() => vi.restoreAllMocks());

describe("WeekScreen", () => {
  it("shows each island on its day and hour, and the current hour", async () => {
    await setup([english]);
    expect(screen.getByRole("heading", { level: 1, name: "Semana del 7 al 13 de diciembre" })).toBeInTheDocument();
    expect(island("Inglés, martes 8, de 18:30 a 20:00")).toBeInTheDocument();
    expect(screen.getByTestId("now")).toBeInTheDocument();
    expect(screen.getByText("07:00")).toBeInTheDocument();
    expect(screen.queryByText("06:00")).not.toBeInTheDocument();
  });

  it("opens earlier when an island needs it", async () => {
    await setup([{ date: "2026-12-08", start_min: 315 }]);
    expect(screen.getByText("06:00")).toBeInTheDocument();
    expect(island(/de 05:15 a 06:15/)).toBeInTheDocument();
  });

  it("goes to the next, previous and current week", async () => {
    const { user } = await setup([english]);
    await user.click(screen.getByRole("button", { name: "Semana siguiente" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Semana del 14 al 20 de diciembre" })).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: /Inglés/ })).not.toBeInTheDocument());
    expect(screen.queryByTestId("now")).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Esta semana" }));
    expect(await screen.findByRole("button", { name: /Inglés/ })).toBeInTheDocument();
  });

  it("creates an island from an empty slot with the name focused", async () => {
    const { user, week } = await setup();
    measure();
    fireEvent.click(screen.getByRole("group", { name: "Semana por horas" }), at(3, 17 * 60 + 10));
    const form = screen.getByRole("form", { name: "Nueva isla" });
    expect(within(form).getByLabelText("Nombre")).toHaveFocus();
    expect(within(form).getByLabelText("Día")).toHaveValue("2026-12-10");
    expect(within(form).getByLabelText("Empieza")).toHaveValue("17:00");
    expect(within(form).getByLabelText("Minutos")).toHaveValue(60);
    await user.keyboard("Leer");
    await user.click(within(form).getByRole("radio", { name: "Familia" }));
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("button", { name: "Leer, jueves 10, de 17:00 a 18:00" })).toBeInTheDocument();
    expect(week.state.islands[0]).toMatchObject({ title: "Leer", theme_id: 4 });
  });

  it("creates Trabajo with its colour in the first island that uses it, and only once", async () => {
    let broken = true;
    const { user, week } = await setup([], {
      overrides: {
        save_island: (a) => {
          if (broken) throw { kind: "internal", field: null, message: "Error interno al acceder a los datos locales." };
          return week.handlers.save_island!(a);
        },
      },
    });
    const fill = async (title: string, start: string) => {
      await user.click(screen.getByRole("button", { name: "Nueva isla" }));
      const form = within(screen.getByRole("form", { name: "Nueva isla" }));
      await user.type(form.getByLabelText("Nombre"), title);
      await user.click(form.getByRole("radio", { name: "Trabajo" }));
      fireEvent.change(form.getByLabelText("Empieza"), { target: { value: start } });
      await user.click(form.getByRole("button", { name: "Guardar" }));
    };
    // The theme is there, the island is not.
    await fill("Informe", "08:00");
    expect(await screen.findByText(/Error interno/)).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole("radio", { name: "Trabajo" })).toBeChecked());
    broken = false;
    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "09:00" } });
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const first = await screen.findByRole("button", { name: "Informe, martes 8, de 09:00 a 10:00" });
    expect(first.closest("[style*='--z']")).toHaveStyle({ "--z": "#5a49e0" });
    expect(screen.getByRole("button", { name: "Editar el tema Trabajo" })).toBeInTheDocument();
    await fill("Llamadas", "16:00");
    expect(await screen.findByRole("button", { name: /^Llamadas, martes 8/ })).toBeInTheDocument();
    const work = week.state.themes.filter((t) => t.name === "Trabajo");
    expect(work).toEqual([expect.objectContaining({ color: "violet" })]);
    expect(week.state.islands.map((i) => i.theme_id)).toEqual([work[0]!.id, work[0]!.id]);
  });

  it("moves an island to Personal, and creates nothing if it is closed without saving", async () => {
    const { user, week } = await setup([english]);
    await user.click(island(/Inglés/));
    await user.click(screen.getByRole("radio", { name: "Personal" }));
    expect(screen.getByRole("radio", { name: "Aprender" })).not.toBeChecked();
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(week.state.themes).toHaveLength(4);
    await user.click(island(/Inglés/));
    await user.click(screen.getByRole("radio", { name: "Personal" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(week.state.themes.at(-1)).toMatchObject({ name: "Personal", color: "brown" }));
    await waitFor(() => expect(week.state.islands[0]!.theme_id).toBe(week.state.themes.at(-1)!.id));
  });

  it("creates no theme for an island without a name or past midnight", async () => {
    const { user, week } = await setup();
    await user.click(screen.getByRole("button", { name: "Nueva isla" }));
    await user.click(screen.getByRole("radio", { name: "Trabajo" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(screen.getByText("Escribe un nombre.")).toBeInTheDocument();
    await user.type(screen.getByLabelText("Nombre"), "Informe");
    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "23:30" } });
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(screen.getByText(/medianoche/)).toBeInTheDocument();
    expect(week.state.themes).toHaveLength(4);
  });

  it("does not offer Trabajo again once it is archived", async () => {
    const { user, week } = await setup();
    week.state.themes.push({ id: 5, key: null, name: "Trabajo", color: "violet", weekly_goal_min: null, archived: true });
    await user.click(screen.getByRole("button", { name: "Semana siguiente" }));
    await user.click(await screen.findByText("Temas archivados"));
    await user.click(screen.getByRole("button", { name: "Nueva isla" }));
    expect(screen.getByRole("radio", { name: "Personal" })).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "Trabajo" })).not.toBeInTheDocument();
  });

  it("rejects an island past midnight next to its field and changes nothing", async () => {
    const { user, week } = await setup([english]);
    await user.click(island(/Inglés/));
    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "23:30" } });
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("antes de medianoche");
    expect(screen.getByLabelText(/Minutos/)).toHaveAttribute("aria-invalid", "true");
    expect(week.state.islands[0]!.start_min).toBe(1110);
  });

  it("edits name, note and done", async () => {
    const { user, week } = await setup([english]);
    await user.click(island(/Inglés/));
    await user.clear(screen.getByLabelText("Nombre"));
    await user.type(screen.getByLabelText("Nombre"), "Francés");
    await user.type(screen.getByLabelText("Nota"), "Unidad 3");
    await user.click(screen.getByLabelText("Hecha"));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("button", { name: /Francés.*hecha/ })).toBeInTheDocument();
    expect(week.state.islands[0]).toMatchObject({ title: "Francés", note: "Unidad 3", done: true });
  });

  it("drags an island to another day and hour, in steps of 15 minutes", async () => {
    const { week } = await setup([english]);
    measure();
    drag(island(/Inglés/), at(1, 1120), at(3, 1003));
    expect(await screen.findByRole("button", { name: "Inglés, jueves 10, de 16:30 a 18:00" })).toBeInTheDocument();
    await waitFor(() => expect(week.state.islands[0]).toMatchObject({ date: "2026-12-10", start_min: 990, duration_min: 90 }));
    // Releasing it opens nothing.
    expect(screen.queryByRole("form")).not.toBeInTheDocument();
  });

  it("lengthens an island from its edge, and Escape cancels a drag", async () => {
    const { week } = await setup([english]);
    measure();
    const grip = island(/Inglés/).querySelector(".wk-grip")!;
    drag(grip, at(1, 1200), at(1, 1229));
    await waitFor(() => expect(week.state.islands[0]!.duration_min).toBe(120));
    fireEvent.pointerDown(island(/Inglés/), at(1, 1120));
    fireEvent.pointerMove(window, at(4, 700));
    fireEvent.keyDown(window, { key: "Escape" });
    fireEvent.pointerUp(window, at(4, 700));
    expect(island(/Inglés, martes 8, de 18:30/)).toBeInTheDocument();
  });

  it("moves with the arrows and keeps the focus", async () => {
    const { user, week } = await setup([english, { date: "2026-12-09", start_min: 600, title: "Compra" }]);
    island(/Inglés/).focus();
    await user.keyboard("{ArrowRight}");
    expect(island(/Inglés, miércoles 9, de 18:30/)).toHaveFocus();
    await user.keyboard("{ArrowDown}{ArrowDown}{Shift>}{ArrowUp}{/Shift}");
    await waitFor(() => expect(week.state.islands[0]).toMatchObject({ date: "2026-12-09", start_min: 1140, duration_min: 75 }));
    await waitFor(() => expect(island(/Inglés, miércoles 9, de 19:00 a 20:15/)).toHaveFocus());
  });

  it("starts from the hour typed in the panel when the island moves on the grid", async () => {
    const { user, week } = await setup([english]);
    measure();
    await user.click(island(/Inglés/));
    await user.type(screen.getByLabelText("Nombre"), " oral");
    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "20:00" } });
    const shown = island(/Inglés, martes 8, de 20:00/);
    shown.focus();
    await user.keyboard("{ArrowDown}");
    await waitFor(() => expect(week.state.islands[0]!.start_min).toBe(1215));
    expect(island(/de 20:15/)).toBeInTheDocument();
    expect(screen.getByLabelText("Empieza")).toHaveValue("20:15");
    // What was typed and not saved is still there.
    expect(screen.getByLabelText("Nombre")).toHaveValue("Inglés oral");

    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "19:00" } });
    drag(island(/de 19:00/), at(1, 1150), at(1, 1225));
    await waitFor(() => expect(week.state.islands[0]!.start_min).toBe(1215));
    await waitFor(() => expect(screen.getByLabelText("Empieza")).toHaveValue("20:15"));
  });

  it("keeps the hour typed in the panel when another island moves, or when the drag is cancelled", async () => {
    const { user, week } = await setup([english, { ...english, date: "2026-12-10", title: "Compra" }]);
    measure();
    await user.click(island(/Inglés/));
    fireEvent.change(screen.getByLabelText("Empieza"), { target: { value: "20:00" } });
    drag(island(/Compra/), at(3, 1120), at(4, 1120));
    await waitFor(() => expect(week.state.islands[1]!.date).toBe("2026-12-11"));
    expect(screen.getByLabelText("Empieza")).toHaveValue("20:00");
    await user.click(island(/Inglés, martes 8, de 20:00/));
    expect(island(/Inglés, martes 8, de 20:00/)).toBeInTheDocument();

    fireEvent.pointerDown(island(/Inglés/), at(1, 1210));
    fireEvent.pointerMove(window, at(3, 1210));
    expect(island(/Inglés, jueves 10/)).toBeInTheDocument();
    fireEvent.keyDown(island(/Inglés/), { key: "Escape" });
    expect(island(/Inglés, martes 8, de 20:00/)).toBeInTheDocument();
    expect(screen.getByLabelText("Empieza")).toHaveValue("20:00");

    // Going to another island leaves what was typed.
    island(/Compra/).focus();
    await user.keyboard("{Enter}");
    expect(island(/Inglés, martes 8, de 18:30/)).toBeInTheDocument();
    expect(week.state.islands[0]!.start_min).toBe(1110);
  });

  it("applies every step of fast key presses, even if a reading arrives late", async () => {
    const { user, week } = await setup([english]);
    const real = week.handlers.get_week!;
    let n = 0;
    slow.get_week = async (a) => {
      const answer = real(a);
      await new Promise((r) => setTimeout(r, n++ % 2 ? 5 : 60));
      return answer;
    };
    island(/Inglés/).focus();
    for (let i = 0; i < 6; i++) {
      await user.keyboard("{ArrowUp}");
      await act(() => new Promise((r) => setTimeout(r, 20)));
    }
    await waitFor(() => expect(week.state.islands[0]!.start_min).toBe(1110 - 6 * 15));
    expect(island(/Inglés, martes 8, de 17:00/)).toBeInTheDocument();
  });

  it("opens where the first island is seen whole", async () => {
    await setup([{ date: "2026-12-08", start_min: 315 }]);
    expect(document.querySelector(".wk-scroll")!.scrollTop).toBeLessThan(5);
    cleanup();
    // Read as soon as it is on the page, as the first frame would show it.
    let first: number | undefined;
    const seen = new MutationObserver(() => {
      if (first === undefined && screen.queryByRole("heading", { name: "Tiempo de la semana" })) first = document.querySelector(".wk-scroll")!.scrollTop;
    });
    seen.observe(document.body, { childList: true, subtree: true });
    await setup([english]);
    seen.disconnect();
    expect(first).toBeGreaterThan(0);
  });

  it("marks islands that share a moment with words, not only colour", async () => {
    await setup([
      { date: "2026-12-11", start_min: 810, title: "Comer" },
      { date: "2026-12-11", start_min: 825, title: "Llamada" },
      { date: "2026-12-11", start_min: 600, title: "Aparte" },
    ]);
    expect(island(/Comer.*se solapa/)).toBeInTheDocument();
    expect(island(/Llamada.*se solapa/)).toBeInTheDocument();
    expect(island(/Aparte/)).not.toHaveAccessibleName(/solapa/);
  });

  it("removes an island and undoes it", async () => {
    const { user, week } = await setup([english]);
    await user.click(island(/Inglés/));
    await user.dblClick(screen.getByRole("button", { name: "Quitar" }));
    await waitFor(() => expect(week.state.islands).toHaveLength(0));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    expect(await screen.findByRole("button", { name: /Inglés, martes 8, de 18:30/ })).toBeInTheDocument();
  });

  it("gives a session an hour, and takes it away without deleting it", async () => {
    const { user, plan, week } = await setup();
    const tray = screen.getByRole("region", { name: "Por colocar" });
    expect(within(tray).getAllByRole("listitem")).toHaveLength(2);
    await user.click(within(tray).getByRole("button", { name: "Dar hora a Sesión B, jueves 10" }));
    expect(screen.getByLabelText("Día")).toHaveValue("2026-12-10");
    expect(screen.getByLabelText("Empieza")).toHaveValue("18:00");
    expect(screen.queryByLabelText("Nombre")).not.toBeInTheDocument();
    const entries = plan.state.entries.length;
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: "Sesión B, jueves 10, de 18:00 a 19:00" }));
    expect(plan.state.entries).toHaveLength(entries);
    await user.click(screen.getByRole("button", { name: "Quitar hora" }));
    await waitFor(() => expect(within(screen.getByRole("region", { name: "Por colocar" })).getAllByRole("listitem")).toHaveLength(2));
    expect(week.state.islands).toHaveLength(0);
    expect(plan.state.entries).toHaveLength(entries);
  });

  it("drops a session from the list onto the week", async () => {
    const { week } = await setup();
    measure();
    const item = within(screen.getByRole("region", { name: "Por colocar" })).getAllByRole("listitem")[1]!;
    drag(item, at(6, 400), at(4, 602));
    expect(await screen.findByRole("button", { name: /Sesión B, viernes 11, de 10:00/ })).toBeInTheDocument();
    expect(week.state.islands[0]!.theme_id).toBe(1);
  });

  it("asks before a week loses its second strength session", async () => {
    const { user, plan, week } = await setup();
    await user.click(screen.getByRole("button", { name: /Dar hora a Sesión B/ }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: /Sesión B, jueves 10/ }));
    const next = () => fireEvent.change(screen.getByLabelText("Día"), { target: { value: "2026-12-15" } });
    next();
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const ask = await screen.findByRole("alertdialog", { name: "Confirmar cambio" });
    await user.click(within(ask).getByRole("button", { name: "Cancelar" }));
    const b = () => plan.state.entries.find((e) => e.id === week.state.islands[0]!.calendar_entry_id)!;
    expect(b().date).toBe("2026-12-10");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: "Hacerlo igualmente" }));
    await waitFor(() => expect(b().date).toBe("2026-12-15"));
    expect(week.state.islands[0]!.date).toBe("2026-12-15");
  });

  it("shows a finished session as done and does not move it", async () => {
    const { user, plan, week, calls } = await setup();
    await user.click(screen.getByRole("button", { name: /Dar hora a Sesión A/ }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: /Sesión A, lunes 7/ }));
    await user.click(screen.getByRole("button", { name: "Marcar como hecha" }));
    const done = await screen.findByRole("button", { name: /Sesión A.*hecha/ });
    expect(plan.state.entries.find((e) => e.id === week.state.islands[0]!.calendar_entry_id)!.status).toBe("completed");
    expect(screen.getByLabelText("Empieza")).toBeDisabled();
    expect(screen.queryByRole("button", { name: "Empezar" })).not.toBeInTheDocument();
    const saves = calls.filter((c) => c === "save_island").length;
    done.focus();
    await user.keyboard("{ArrowRight}");
    expect(calls.filter((c) => c === "save_island")).toHaveLength(saves);
  });

  it("starts the guided session from its island", async () => {
    const view = { session: { id: 1 } };
    const start = vi.fn(() => view);
    const { user, week, onStarted } = await setup([], { overrides: { start_workout: start } });
    await user.click(screen.getByRole("button", { name: /Dar hora a Sesión A/ }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: /Sesión A, lunes 7/ }));
    await user.click(screen.getByRole("button", { name: "Empezar" }));
    await waitFor(() => expect(onStarted).toHaveBeenCalledWith(view));
    expect(start).toHaveBeenCalledWith({ input: { type: "calendar_entry", entry_id: week.state.islands[0]!.calendar_entry_id }, today: "2026-12-08" });
  });

  it("previews the proposed hours and saves them only when accepted", async () => {
    const { user, week, calls } = await setup([{ date: "2026-12-10", start_min: 1080 }]);
    await user.click(screen.getByRole("button", { name: "Proponer horas" }));
    expect(await screen.findByRole("img", { name: /Propuesta: Sesión B, jueves 10, de 17:00/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(week.state.islands).toHaveLength(1);
    expect(screen.queryByRole("img", { name: /Propuesta/ })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Proponer horas" }));
    await user.dblClick(await screen.findByRole("button", { name: "Aceptar" }));
    await waitFor(() => expect(week.state.islands).toHaveLength(3));
    expect(calls.filter((c) => c === "apply_week_proposal")).toHaveLength(1);
    expect(await screen.findByRole("heading", { name: "Todo tiene hora" })).toBeInTheDocument();
  });

  it("says that nothing has an hour in an empty week, not that everything has it", async () => {
    await setup([], { withPlan: false });
    const summary = await screen.findByRole("region", { name: "Nada con hora todavía" });
    expect(summary).toHaveTextContent("Pulsa un hueco para reservar tiempo");
    expect(screen.queryByText("Todo tiene hora")).not.toBeInTheDocument();
  });

  it("claims nothing about the hours of what it could not read", async () => {
    const empty = mockWeekState(mockPlanState({ withPlan: false, today: "2026-12-08" })).handlers.get_week!;
    await setup([], { withPlan: false, overrides: { get_week: (a) => ({ ...(empty(a) as object), meals_status: "failed" }) } });
    expect(await screen.findByRole("heading", { name: "Nada por colocar" })).toBeInTheDocument();
    expect(screen.queryByText(/Tus sesiones, comidas y estudio aparecerán/)).not.toBeInTheDocument();
  });

  it("names the sessions that do not fit or change day", async () => {
    const placed = [{ calendar_entry_id: 1, title: "Workout A", date: "2026-12-09", start_min: 1080, duration_min: 60, changes_day: true }];
    const no_room = [{ calendar_entry_id: 2, date: "2026-12-10", kind: "strength", title: "Workout B", duration_min: 60, movable: true }];
    const { user } = await setup([], { overrides: { propose_week: () => ({ placed, no_room }) } });
    await user.click(screen.getByRole("button", { name: "Proponer horas" }));
    expect(await screen.findByText(/miércoles 9 a las 18:00, cambia de día/)).toBeInTheDocument();
    expect(screen.getByText("Sin hueco esta semana: Sesión B.")).toBeInTheDocument();
  });

  it("copies its own islands to the next week once", async () => {
    const { user, week } = await setup([english]);
    await user.dblClick(screen.getByRole("button", { name: "Copiar a la próxima" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Semana del 14 al 20 de diciembre" })).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: /Inglés, martes 15/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Semana anterior" }));
    await screen.findByRole("button", { name: /Inglés, martes 8/ });
    await user.click(screen.getByRole("button", { name: "Copiar a la próxima" }));
    expect(await screen.findByText("No hay islas nuevas que copiar")).toBeInTheDocument();
    expect(week.state.islands).toHaveLength(2);
  });

  it("creates, edits, archives and restores themes, and shows what is left of a goal", async () => {
    const { user, week } = await setup([{ date: "2026-12-08", start_min: 600, duration_min: 30 }]);
    await user.click(screen.getByRole("button", { name: "Editar el tema Aprender" }));
    await user.type(screen.getByLabelText(/Objetivo semanal/), "90");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByText("30 min de 1 h 30 min")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Añadir tema" }));
    await user.type(screen.getByLabelText("Nombre"), "aprender");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Ya hay un tema con ese nombre.");
    await user.clear(screen.getByLabelText("Nombre"));
    await user.type(screen.getByLabelText("Nombre"), "Lectura");
    await user.click(screen.getByRole("radio", { name: "Violeta" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await screen.findByRole("button", { name: "Editar el tema Lectura" });
    expect(week.state.themes.at(-1)).toMatchObject({ name: "Lectura", color: "violet" });

    await user.click(screen.getByRole("button", { name: "Editar el tema Aprender" }));
    await user.click(screen.getByRole("button", { name: "Archivar" }));
    await user.click(await screen.findByRole("button", { name: "Nueva isla" }));
    expect(screen.queryByRole("radio", { name: "Aprender" })).not.toBeInTheDocument();
    expect(screen.getByRole("radio", { name: "Lectura" })).toBeInTheDocument();
    expect(island(/Inglés/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    await user.click(screen.getByText("Temas archivados"));
    await user.click(screen.getByRole("button", { name: "Recuperar el tema Aprender" }));
    await waitFor(() => expect(week.state.themes[2]!.archived).toBe(false));
  });

  it("explains a failure without losing what is on screen", async () => {
    const { user } = await setup([english], { overrides: { copy_week: () => { throw { kind: "internal", field: null, message: "Error interno al acceder a los datos locales." }; } } });
    await user.click(screen.getByRole("button", { name: "Copiar a la próxima" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Error interno");
    expect(island(/Inglés/)).toBeInTheDocument();
  });
});
