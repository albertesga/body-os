import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { LEARN_NEEDS_SETUP, mockLearnState, type LearnOptions } from "../../test/learnFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { WeekScreen } from "./WeekScreen";

const BLOCKS: LearnOptions["blocks"] = [
  { date: "2026-12-08", domain_id: "history", start_min: 1140, status: "done" },
  { date: "2026-12-10", domain_id: "english", start_min: 1140, duration_min: 20 },
  { date: "2026-12-09", domain_id: null, title: "Vídeo de Roma", duration_min: 30 },
];

/** Thursday 10 at 13:20. */
async function setup(o: LearnOptions = { blocks: BLOCKS }, handlers: Parameters<typeof mockBackend>[1] = {}) {
  const plan = mockPlanState({ today: "2026-12-10" });
  const learn = mockLearnState(o);
  const week = mockWeekState(plan, [], undefined, learn);
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers, ...learn.handlers, ...handlers });
  const onStudy = vi.fn();
  render(<WeekScreen today="2026-12-10" now={() => new Date(2026, 11, 10, 13, 20)} onStarted={vi.fn()} onCook={vi.fn()} onStudy={onStudy} />);
  await screen.findByRole("heading", { name: "Tiempo de la semana" });
  return { user: userEvent.setup(), learn, week, backend, onStudy };
}
const block = (name: RegExp) => screen.findByRole("button", { name });
const ENGLISH = /^Inglés, jueves 10, de 19:00 a 19:20$/;
const panel = () => screen.getByRole("region", { name: "Estudio" });
const summary = () => screen.getByRole("heading", { name: "Estudio" }).closest("section")!;

/** The seven columns measure 100 px each, from 06:00 (y = 0) at 1 px per minute. */
const at = (day: number, min: number) => ({ clientX: day * 100 + 50, clientY: min - 360, button: 0 });
const measure = () =>
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(() => ({ left: 0, top: 0, width: 700, height: 1080, right: 700, bottom: 1080, x: 0, y: 0, toJSON: () => ({}) }));
function drag(el: Element, from: ReturnType<typeof at>, to: ReturnType<typeof at>) {
  measure();
  fireEvent.pointerDown(el, from);
  fireEvent.pointerMove(window, to);
  fireEvent.pointerUp(window, to);
}
afterEach(() => vi.restoreAllMocks());

describe("Study in the week", () => {
  it("shows it at its hour, what is done and what still waits for one", async () => {
    await setup();
    expect(await block(ENGLISH)).toBeInTheDocument();
    expect(await block(/^Historia, martes 8, de 19:00 a 19:15, hecha$/)).toHaveTextContent("✓");
    expect(within(summary()).getByText("3 sesiones, 1 hecha.")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Por colocar" }).closest("section")).toHaveTextContent("Vídeo de Romamiércoles 9, 30 min");
    expect(screen.getByRole("button", { name: "Editar el tema Aprender" })).toHaveTextContent("35 min");
  });

  it("reserves some study from a new island of Aprender", async () => {
    const { user, backend, week } = await setup({});
    measure();
    fireEvent.click(screen.getByRole("group", { name: "Semana por horas" }), at(1, 19 * 60));
    const form = screen.getByRole("form", { name: "Nueva isla" });
    expect(within(form).queryByLabelText("Qué vas a estudiar")).not.toBeInTheDocument();
    await user.click(within(form).getByRole("radio", { name: "Aprender" }));
    await user.selectOptions(await within(form).findByLabelText("Qué vas a estudiar"), "Inglés");
    const minutes = within(form).getByLabelText("Minutos");
    expect(minutes).toHaveValue(12);
    await user.clear(minutes);
    await user.type(minutes, "20");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    expect(await block(/^Inglés, martes 8, de 19:00 a 19:20$/)).toBeInTheDocument();
    expect(backend.callsTo("learn_save_block")[0]!.args.input).toEqual({ id: null, domain_id: "english", date: "2026-12-08", start_min: 1140, duration_min: 20 });
    expect(week.state.islands).toHaveLength(0);
  });

  it("a workshop takes its hour and starts the next session of the path", async () => {
    const { user, backend, onStudy } = await setup({ music: 0 });
    measure();
    fireEvent.click(screen.getByRole("group", { name: "Semana por horas" }), at(3, 20 * 60));
    const form = screen.getByRole("form", { name: "Nueva isla" });
    await user.click(within(form).getByRole("radio", { name: "Aprender" }));
    const subject = await within(form).findByLabelText("Qué vas a estudiar");
    await user.selectOptions(subject, "Inglés");
    await user.selectOptions(subject, "Producción musical");
    expect(within(form).getByLabelText("Minutos")).toHaveValue(60);
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await user.click(await block(/^Producción musical, jueves 10, de 20:00 a 21:00$/));
    expect(backend.callsTo("learn_save_block")[0]!.args.input).toMatchObject({ domain_id: "core-music-production", duration_min: 60 });
    await user.click(within(panel()).getByRole("button", { name: "Estudiar" }));
    expect(onStudy).toHaveBeenCalledWith(expect.objectContaining({ kind: "workshop", domainId: "core-music-production" }));
  });

  it("an island of Aprender without a domain is just an island", async () => {
    const { user, week, backend } = await setup({});
    measure();
    fireEvent.click(screen.getByRole("group", { name: "Semana por horas" }), at(1, 19 * 60));
    await user.keyboard("Guitarra");
    await user.click(screen.getByRole("radio", { name: "Aprender" }));
    await screen.findByLabelText("Qué vas a estudiar");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await block(/^Guitarra, martes 8, de 19:00 a 20:00$/)).toBeInTheDocument();
    expect(week.state.islands).toHaveLength(1);
    expect(backend.callsTo("learn_save_block")).toHaveLength(0);
  });

  it("gives an hour to the one that has none, in the slot that is free", async () => {
    const { user, learn } = await setup({ blocks: [{ date: "2026-12-11", domain_id: null, title: "Vídeo de Roma", duration_min: 30 }] });
    await user.click(await block(/^Dar hora a Vídeo de Roma, viernes 11$/));
    expect(await within(panel()).findByLabelText("Empieza")).toHaveValue("19:00");
    expect(within(panel()).queryByRole("button", { name: "Estudiar" })).not.toBeInTheDocument();
    await user.click(within(panel()).getByRole("button", { name: "Dar hora" }));
    expect(await block(/^Vídeo de Roma, viernes 11, de 19:00 a 19:30$/)).toBeInTheDocument();
    expect(learn.state.blocks[0]).toMatchObject({ start_min: 1140, domain_id: null });
  });

  it("moves one by dragging and makes it longer with the keyboard, five minutes each time", async () => {
    const { user, backend } = await setup();
    drag(await block(ENGLISH), at(3, 1145), at(4, 1085));
    const moved = await block(/^Inglés, viernes 11, de 18:00 a 18:20$/);
    await waitFor(() => expect(backend.callsTo("learn_save_block")[0]!.args.input).toMatchObject({ date: "2026-12-11", start_min: 1080, duration_min: 20 }));
    moved.focus();
    await user.keyboard("{Shift>}{ArrowDown}{/Shift}");
    expect(await block(/^Inglés, viernes 11, de 18:00 a 18:25$/)).toBeInTheDocument();
  });

  it("does not accept a session longer than the profile allows", async () => {
    const { user, backend } = await setup();
    await user.click(await block(ENGLISH));
    const minutes = within(panel()).getByLabelText("Minutos");
    await user.clear(minutes);
    await user.type(minutes, "90");
    await user.click(within(panel()).getByRole("button", { name: "Guardar la hora" }));
    expect(within(panel()).getByText("La sesión debe durar entre 5 y 60 minutos.")).toBeInTheDocument();
    expect(minutes).toHaveAttribute("aria-invalid", "true");
    expect(backend.callsTo("learn_save_block")).toHaveLength(0);
  });

  it("starts one from its panel", async () => {
    const { user, onStudy, learn } = await setup();
    await user.click(await block(ENGLISH));
    await user.click(within(panel()).getByRole("button", { name: "Estudiar" }));
    expect(onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "english", minutes: 20, blockId: learn.state.blocks[1]!.id });
  });

  it("one that is done stays where it is", async () => {
    const { user, backend } = await setup();
    const done = await block(/^Historia, martes 8/);
    expect(done.querySelector(".wk-grip")).toBeNull();
    drag(done, at(1, 1145), at(4, 1085));
    await user.click(done);
    expect(panel()).toHaveTextContent("Hecha: 15 min de estudio. Se queda en su hora.");
    expect(within(panel()).queryByLabelText("Día")).not.toBeInTheDocument();
    expect(backend.callsTo("learn_save_block")).toHaveLength(0);
    await user.click(within(panel()).getByRole("button", { name: "Volver a dejarla pendiente" }));
    expect(await block(/^Historia, martes 8, de 19:00 a 19:15$/)).toBeInTheDocument();
  });

  it("one of a past day is still there, without a warning, and can be moved", async () => {
    const { user } = await setup({ blocks: [{ date: "2026-12-07", domain_id: "humor", start_min: 1140 }] });
    await user.click(await block(/^Humor, lunes 7, de 19:00 a 19:15$/));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(document.body).not.toHaveTextContent(/retras|atrasad/i);
    fireEvent.change(within(panel()).getByLabelText("Día"), { target: { value: "2026-12-11" } });
    await user.click(within(panel()).getByRole("button", { name: "Guardar la hora" }));
    expect(await block(/^Humor, viernes 11, de 19:00 a 19:15$/)).toBeInTheDocument();
  });

  it("removes one and brings it back", async () => {
    const { user } = await setup();
    await user.click(await block(ENGLISH));
    await user.click(within(panel()).getByRole("button", { name: "Quitar" }));
    await waitFor(() => expect(screen.queryByRole("button", { name: ENGLISH })).not.toBeInTheDocument());
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    expect(await block(ENGLISH)).toBeInTheDocument();
  });

  it("shares the study out: shown first, one can be left out, and it can be undone", async () => {
    const { user, backend, learn } = await setup({ blocks: [{ date: "2026-12-11", domain_id: "history", duration_min: 15 }] });
    await user.click(within(summary()).getByRole("button", { name: "Repartir el estudio" }));
    const proposal = (await screen.findByRole("heading", { name: "Estudio propuesto" })).closest("section")!;
    expect(within(proposal).getAllByRole("listitem")).toHaveLength(2);
    expect(screen.getByTitle("Propuesta: Historia, viernes 11, de 19:00 a 19:15")).toBeInTheDocument();
    expect(backend.callsTo("learn_save_block")).toHaveLength(0);
    await user.click(within(proposal).getByRole("button", { name: /^Aceptar/ }));
    expect(await block(/^Historia, viernes 11, de 19:00 a 19:15$/)).toBeInTheDocument();
    expect(learn.state.blocks).toHaveLength(2);
    await user.click(await screen.findByRole("button", { name: "Deshacer" }));
    await waitFor(() => expect(learn.state.blocks.map((b) => [b.status, b.start_min])).toEqual([["pending", null], ["removed", 1140]]));
  });

  it("says which day has no room and does not force it", async () => {
    const { user } = await setup({}, { learn_propose_week: () => ({ placed: [], full_days: ["2026-12-10"] }) });
    await user.click(within(summary()).getByRole("button", { name: "Repartir el estudio" }));
    expect(await screen.findByText("Sin hueco: jueves 10.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Aceptar" })).not.toBeInTheDocument();
  });

  it("does not mention study until Aprender is set up", async () => {
    await setup({ state: LEARN_NEEDS_SETUP });
    expect(screen.queryByRole("heading", { name: "Estudio" })).not.toBeInTheDocument();
  });

  it("says that the study could not be read, and the rest of the week is there", async () => {
    await setup({ state: { ...LEARN_NEEDS_SETUP, status: "unavailable", message: "No se han podido abrir los datos de Aprender." } });
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido leer tu estudio.");
    expect(screen.getByRole("group", { name: "Semana por horas" })).toBeInTheDocument();
  });
});
