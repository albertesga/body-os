import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { ThemeKey } from "../../../ipc/bindings/ThemeKey";
import { externalEvent } from "../../../test/calendarFixtures";
import { mockBackend, PROFILE } from "../../../test/fixtures";
import { mockFoodState, NEEDS_SETUP } from "../../../test/foodFixtures";
import { LEARN_NEEDS_SETUP, mockLearnState } from "../../../test/learnFixtures";
import { mockPadelState, type MatchSeed } from "../../../test/padelFixtures";
import { mockPlanState } from "../../../test/planFixtures";
import { mockWeekState } from "../../../test/weekFixtures";
import { WeekScreen } from "../WeekScreen";

const TODAY = "2026-12-14";
type Handlers = Record<string, (a: Record<string, unknown>) => unknown>;

/** Monday 14 at 9:00, with the islands of the week before. The plan brings its sessions. */
async function setup(o: { islands?: Parameters<typeof mockWeekState>[1]; matches?: MatchSeed[]; plan?: boolean; learn?: boolean; music?: boolean; food?: boolean; today?: string; monday?: string; handlers?: (h: Handlers) => Handlers } = {}) {
  const today = o.today ?? TODAY;
  const plan = mockPlanState({ withPlan: o.plan ?? false, today });
  const food = mockFoodState(o.food ? {} : { state: NEEDS_SETUP });
  const learn = mockLearnState(o.music ? { music: 0 } : o.learn ? { blocks: [{ date: "2026-12-16", domain_id: "english" }] } : { state: LEARN_NEEDS_SETUP });
  const week = mockWeekState(plan, o.islands, food, learn);
  const padel = mockPadelState(plan, week, today, o.matches);
  const base: Handlers = { ...plan.handlers, ...food.handlers, ...learn.handlers, ...week.handlers, ...padel.handlers };
  const backend = mockBackend({ profile: PROFILE }, { ...base, ...o.handlers?.(base) });
  const prep = { onDone: vi.fn(), onSetUp: vi.fn() };
  render(<WeekScreen today={today} monday={o.monday ?? "2026-12-14"} prep={prep} now={() => new Date(2026, 11, 14, 9)} onStarted={vi.fn()} onCook={vi.fn()} onStudy={vi.fn()} />);
  await screen.findByRole("heading", { level: 2, name: "¿Qué se repite?" });
  const user = userEvent.setup();
  const go = (name: RegExp) => user.click(within(screen.getByRole("navigation", { name: "Pasos" })).getByRole("button", { name }));
  return { user, backend, plan, week, padel, prep, go };
}
const button = (name: RegExp | string) => screen.getByRole("button", { name });
const piano = { date: "2026-12-08", start_min: 1200, title: "Piano", theme_id: 4 };

describe("Preparing the week", () => {
  it("goes through the steps in order and ends in the same week", async () => {
    const { user, prep } = await setup();
    expect(screen.getByRole("heading", { level: 1, name: "Prepara tu semana" })).toBeInTheDocument();
    expect(screen.getByText("Semana del 14 al 20 de diciembre")).toBeInTheDocument();
    for (const h of ["¿Cuándo juegas?", "¿Qué más quieres hacer?", "Tus entrenos", "Tu estudio", "Tus comidas", "Así queda tu semana"]) {
      await user.click(button("Siguiente"));
      expect(screen.getByRole("heading", { level: 2, name: h })).toHaveFocus();
      expect(screen.getByRole("group", { name: "Semana por horas" })).toBeInTheDocument();
    }
    await user.click(button("Ir a la semana"));
    expect(prep.onDone).toHaveBeenCalledWith("2026-12-14");
  });

  it("changes to the next week", async () => {
    const { user } = await setup();
    await user.click(button("La próxima"));
    expect(await screen.findByText("Semana del 21 al 27 de diciembre")).toBeInTheDocument();
    expect(button("La próxima")).toHaveAttribute("aria-pressed", "true");
  });

  it("repeats only the chosen islands of last week, and then offers them no more", async () => {
    const { user, week, go } = await setup({ islands: [piano, { date: "2026-12-10", start_min: 600, title: "Compra", theme_id: 4, done: true }] });
    await user.click(await screen.findByRole("checkbox", { name: /Compra/ }));
    // Another step and back: what was unticked stays so.
    await go(/Pádel/);
    await go(/Repetir/);
    await user.click(button("Repetir 1 isla"));
    expect(await screen.findByRole("button", { name: "Piano, martes 15, de 20:00 a 21:00" })).toBeInTheDocument();
    expect(week.state.islands.filter((i) => i.date >= TODAY).map((i) => i.title)).toEqual(["Piano"]);
    await waitFor(() => expect(screen.queryByRole("checkbox", { name: /Piano/ })).not.toBeInTheDocument());
    expect(screen.getByRole("checkbox", { name: /Compra/ })).toBeInTheDocument();
  });

  it("says when there is nothing to repeat", async () => {
    await setup();
    expect(await screen.findByText(/La semana anterior no tiene islas que repetir/)).toBeInTheDocument();
  });

  it("adds music to three days at once, in a theme of its own", async () => {
    const { user, week, go } = await setup();
    await go(/Lo tuyo/);
    await user.click(button("Música"));
    expect(screen.getByRole("radio", { name: "Música (nuevo)" })).toBeChecked();
    const form = within(screen.getByRole("form", { name: "Añadir lo tuyo" }));
    for (const d of ["lunes 14", "miércoles 16", "viernes 18"]) await user.click(form.getByRole("checkbox", { name: d }));
    const shown = vi.fn();
    Element.prototype.scrollIntoView = function () {
      shown(this.getAttribute("aria-label"));
    };
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    expect(await screen.findByRole("button", { name: "Música, viernes 18, de 20:00 a 20:45" })).toBeInTheDocument();
    await waitFor(() => expect(shown).toHaveBeenCalledWith("Música, lunes 14, de 20:00 a 20:45"));
    // @ts-expect-error jsdom has none
    delete Element.prototype.scrollIntoView;
    const theme = week.state.themes.find((t) => t.name === "Música")!;
    expect(week.state.islands).toHaveLength(3);
    expect(week.state.islands.every((i) => i.theme_id === theme.id && i.duration_min === 45)).toBe(true);
    expect(screen.getByRole("radio", { name: "Música" })).toBeChecked();
  });

  it("adds work to three days in its own theme, with its colour", async () => {
    const { user, week, go } = await setup();
    await go(/Lo tuyo/);
    await user.click(button("Trabajo"));
    expect(screen.getAllByRole("radio", { name: /Trabajo/ })).toHaveLength(1);
    expect(screen.getByRole("radio", { name: "Trabajo" })).toBeChecked();
    expect(screen.getByRole("radio", { name: "Personal" })).toBeInTheDocument();
    const form = within(screen.getByRole("form", { name: "Añadir lo tuyo" }));
    for (const d of ["lunes 14", "martes 15", "miércoles 16"]) await user.click(form.getByRole("checkbox", { name: d }));
    fireEvent.change(form.getByLabelText(/Hora|Empieza/), { target: { value: "09:00" } });
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    expect(await screen.findByRole("button", { name: /^Trabajo, miércoles 16, de 09:00/ })).toBeInTheDocument();
    const work = week.state.themes.filter((t) => t.name === "Trabajo");
    expect(work).toEqual([expect.objectContaining({ color: "violet" })]);
    expect(week.state.islands.map((i) => i.theme_id)).toEqual(Array(3).fill(work[0]!.id));
  });

  it("uses Trabajo if it was created in an island after picking it", async () => {
    const { user, week, go } = await setup({ islands: [{ ...piano, date: "2026-12-15" }] });
    await go(/Lo tuyo/);
    await user.click(button("Trabajo"));
    await user.click(button("Piano, martes 15, de 20:00 a 21:00"));
    const panel = within(screen.getByRole("form", { name: "Isla" }));
    await user.click(panel.getByRole("radio", { name: "Trabajo" }));
    await user.click(panel.getByRole("button", { name: "Guardar" }));
    const form = within(await screen.findByRole("form", { name: "Añadir lo tuyo" }));
    await waitFor(() => expect(form.getAllByRole("radio", { name: /Trabajo/ })).toHaveLength(1));
    expect(form.getByRole("radio", { name: "Trabajo" })).toBeChecked();
    await user.click(form.getByRole("checkbox", { name: "jueves 17" }));
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    await waitFor(() => expect(week.state.islands).toHaveLength(2));
    expect(new Set(week.state.islands.map((i) => i.theme_id)).size).toBe(1);
  });

  it("adds workshops of an hour to several days, and then does not suggest music", async () => {
    const { user, backend, go } = await setup({ music: true });
    await go(/Lo tuyo/);
    expect(button("Lectura")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole("button", { name: "Música" })).not.toBeInTheDocument());
    await go(/Estudio/);
    const form = within(screen.getByRole("form", { name: "Añadir Producción musical" }));
    for (const d of ["lunes 14", "miércoles 16", "viernes 18"]) await user.click(form.getByRole("checkbox", { name: d }));
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    expect(await screen.findByRole("button", { name: "Producción musical, viernes 18, de 20:00 a 21:00" })).toBeInTheDocument();
    expect(backend.callsTo("learn_save_block").map((c) => c.args.input)).toEqual(
      ["2026-12-14", "2026-12-16", "2026-12-18"].map((date) => ({ id: null, domain_id: "core-music-production", date, start_min: 1200, duration_min: 60 })),
    );
  });

  it("without that domain the study step is as it was", async () => {
    const { go } = await setup({ learn: true });
    await go(/Estudio/);
    expect(screen.queryByRole("form", { name: /Producción musical/ })).not.toBeInTheDocument();
    await go(/Lo tuyo/);
    expect(button("Música")).toBeInTheDocument();
  });

  it("asks for a day and does not let past ones be chosen", async () => {
    const { user, backend, go } = await setup({ today: "2026-12-16" });
    await go(/Lo tuyo/);
    const form = within(screen.getByRole("form", { name: "Añadir lo tuyo" }));
    expect(form.getByRole("checkbox", { name: "martes 15" })).toBeDisabled();
    expect(form.getByRole("checkbox", { name: "miércoles 16" })).toBeEnabled();
    await user.click(button("Lectura"));
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    expect(form.getByRole("alert")).toHaveTextContent("Elige al menos un día.");
    expect(backend.callsTo("save_island")).toHaveLength(0);
  });

  it("keeps the days saved before a failure and does not repeat them", async () => {
    let fail = true;
    const { user, week, go } = await setup({
      handlers: (h) => ({
        save_island: (a) => {
          if (fail && (a.island as { date: string }).date === "2026-12-16") throw { kind: "internal", field: null, message: "No se ha podido guardar." };
          return h.save_island!(a);
        },
      }),
    });
    await go(/Lo tuyo/);
    await user.click(button("Música"));
    const form = within(screen.getByRole("form", { name: "Añadir lo tuyo" }));
    await user.click(form.getByRole("checkbox", { name: "lunes 14" }));
    await user.click(form.getByRole("checkbox", { name: "miércoles 16" }));
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    expect(await form.findByText("No se ha podido guardar.")).toBeInTheDocument();
    expect(form.getByRole("checkbox", { name: "lunes 14" })).not.toBeChecked();
    fail = false;
    await user.click(form.getByRole("button", { name: "Añadir a la semana" }));
    await waitFor(() => expect(week.state.islands.map((i) => i.date)).toEqual(["2026-12-14", "2026-12-16"]));
    expect(week.state.themes.filter((t) => t.name === "Música")).toHaveLength(1);
  });

  it("adds a match with opponents, and one without an hour", async () => {
    const { user, padel, plan, go } = await setup();
    await go(/Pádel/);
    const form = within(screen.getByRole("form", { name: "Añadir pádel" }));
    await user.click(form.getByRole("checkbox", { name: "sábado 19" }));
    await user.click(form.getByRole("button", { name: "Añadir partido" }));
    expect(await screen.findByText("sábado 19, sin hora")).toBeInTheDocument();
    await user.click(form.getByRole("checkbox", { name: "jueves 17" }));
    await user.type(form.getByLabelText(/Hora/), "19:00");
    await user.type(form.getByLabelText(/Rivales/), "Ana y Luis");
    await user.click(form.getByRole("button", { name: "Añadir partido" }));
    expect(await screen.findByRole("button", { name: "Pádel, jueves 17, de 19:00 a 20:30" })).toBeInTheDocument();
    const id = plan.state.entries.find((e) => e.date === "2026-12-17")!.id;
    expect(padel.saved.get(id)?.opponents).toBe("Ana y Luis");
    await user.click(button("Poner hora: partido del sábado 19"));
    expect(screen.getByRole("dialog", { name: "Partido" })).toBeInTheDocument();
  });

  it("keeps the opponents when a day fails, for the next try", async () => {
    let fail = true;
    const { user, padel, plan, go } = await setup({
      handlers: (h) => ({
        save_padel_match: (a) => {
          if (fail && (a.input as { date: string }).date === "2026-12-19") throw { kind: "validation", field: "date", message: "Ese día está lleno." };
          return h.save_padel_match!(a);
        },
      }),
    });
    await go(/Pádel/);
    const form = within(screen.getByRole("form", { name: "Añadir pádel" }));
    for (const d of ["jueves 17", "sábado 19"]) await user.click(form.getByRole("checkbox", { name: d }));
    await user.type(form.getByLabelText(/Rivales/), "Ana y Luis");
    await user.click(form.getByRole("button", { name: "Añadir partido" }));
    expect(await form.findByText("Ese día está lleno.")).toBeInTheDocument();
    fail = false;
    await user.click(form.getByRole("button", { name: "Añadir partido" }));
    expect(await screen.findByText("sábado 19, sin hora")).toBeInTheDocument();
    expect(plan.state.entries.map((e) => padel.saved.get(e.id)?.opponents)).toEqual(["Ana y Luis", "Ana y Luis"]);
    expect(form.getByLabelText(/Rivales/)).toHaveValue("");
  });

  it("comes back to the step with what was typed after opening an island", async () => {
    const { user, go } = await setup({ islands: [{ ...piano, date: "2026-12-15" }] });
    await go(/Lo tuyo/);
    await user.type(screen.getByLabelText("Nombre"), "Ajedrez");
    await user.click(button(/^Piano, martes 15/));
    expect(screen.getByRole("form", { name: "Isla" })).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Añadir lo tuyo" })).not.toBeInTheDocument();
    await user.click(button("Cerrar"));
    expect(screen.getByLabelText("Nombre")).toHaveValue("Ajedrez");
  });

  it("proposes hours for the training and never for a match", async () => {
    const { user, backend, plan, go } = await setup({ plan: true, matches: [{ date: "2026-12-19" }] });
    await go(/Entrenos/);
    const match = plan.state.entries.find((e) => e.title === "Pádel")!.id;
    expect(screen.getByText(/Hay pádel sin hora/)).toBeInTheDocument();
    await user.click(button("Proponer horas"));
    expect(backend.callsTo("apply_week_proposal")).toHaveLength(0);
    await user.click(await screen.findByRole("button", { name: "Aceptar" }));
    expect(await screen.findByText("Todos tus entrenos tienen hora.")).toBeInTheDocument();
    const placed = backend.callsTo("apply_week_proposal")[0]!.args.placed as { calendar_entry_id: number }[];
    expect(placed.length).toBeGreaterThan(0);
    expect(placed.map((p) => p.calendar_entry_id)).not.toContain(match);
    await go(/Repaso/);
    expect(screen.getByText("1 partido sin hora")).toBeInTheDocument();
  });

  it("without a plan, Comida or Aprender, says so and goes to set them up", async () => {
    const { user, prep, go } = await setup();
    await go(/Entrenos/);
    await user.click(button("Ir a tu plan"));
    await go(/Estudio/);
    await user.click(button("Configurar Aprender"));
    await go(/Comidas/);
    await user.click(button("Configurar Comida"));
    expect(prep.onSetUp.mock.calls).toEqual([["plan"], ["learn"], ["food"]]);
    expect(button("Siguiente")).toBeEnabled();
  });

  it("shares out the study and creates the meals", async () => {
    const { user, backend, go } = await setup({ learn: true, food: true });
    await go(/Estudio/);
    expect(button(/^Dar hora a .*miércoles 16$/)).toBeInTheDocument();
    await user.click(button("Repartir el estudio"));
    await user.click(await screen.findByRole("button", { name: "Aceptar" }));
    await waitFor(() => expect(backend.callsTo("learn_save_block").length).toBeGreaterThan(0));
    await go(/Comidas/);
    await user.click(button("Crear mis comidas"));
    await waitFor(() => expect(backend.callsTo("fill_meal_week")[0]!.args).toMatchObject({ date: "2026-12-14", replace: false }));
  });

  it("tells the events of other calendars apart in the review", async () => {
    const { user, week, go } = await setup();
    week.state.externalStatus = "ready";
    week.state.external = [externalEvent({ date: "2026-12-22", start_min: 600, title: "Dentista", calendar: "Trabajo" }), externalEvent({ date: "2026-12-23", all_day: true, title: "Fiesta", calendar: "Festivos" })];
    await user.click(button("La próxima"));
    await screen.findByText("Semana del 21 al 27 de diciembre");
    await go(/Repaso/);
    const day = async (name: string) => within((await screen.findByRole("heading", { level: 3, name })).closest("li")!);
    expect((await day("Martes 22")).getByText("Dentista")).toHaveTextContent("Del calendario Trabajo");
    expect((await day("Miércoles 23")).getByText("Fiesta")).toHaveTextContent("Del calendario Festivos");
  });

  it("reviews each day, what overlaps and what is left, and leads to its step", async () => {
    const { user, week, go } = await setup({ plan: true, matches: [{ date: "2026-12-17", start_min: 1140 }], islands: [{ date: "2026-12-17", start_min: 1170, title: "Música", theme_id: 4 }] });
    expect(week.state.themes.map((t) => t.key as ThemeKey)).toContain("family");
    await go(/Repaso/);
    const day = within(screen.getByRole("heading", { level: 3, name: "Jueves 17" }).closest("li")!);
    expect(day.getByText("19:00")).toBeInTheDocument();
    expect(day.getAllByText("Se solapa")).toHaveLength(2);
    expect(screen.getByRole("heading", { level: 2, name: "Tiempo de la semana" })).toBeInTheDocument();
    await user.click(button(/^Colocar: .*entreno/));
    expect(screen.getByRole("heading", { level: 2, name: "Tus entrenos" })).toBeInTheDocument();
  });
});
