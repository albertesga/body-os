import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPadelState, type MatchSeed } from "../../test/padelFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWeekState } from "../../test/weekFixtures";
import { MatchesScreen } from "./MatchesScreen";

const TODAY = "2026-12-08";

async function setup(seed: MatchSeed[] = [], overrides: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const user = userEvent.setup();
  const plan = mockPlanState({ today: TODAY });
  const week = mockWeekState(plan);
  const padel = mockPadelState(plan, week, TODAY, seed);
  const backend = mockBackend({ profile: PROFILE }, { ...plan.handlers, ...week.handlers, ...padel.handlers, ...overrides });
  render(<MatchesScreen today={TODAY} />);
  await screen.findByRole("button", { name: "Añadir partido" });
  return { user, plan, week, backend };
}
const section = (name: string) => within(screen.getByRole("region", { name }));
const form = () => screen.findByRole("form", { name: "Datos del partido" });
const set = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const games = (n: number, own: string, theirs: string) => {
  if (own) set(`Set ${n}, vosotros`, own);
  if (theirs) set(`Set ${n}, rivales`, theirs);
};
const inputs = (backend: ReturnType<typeof mockBackend>) => backend.callsTo("save_padel_match").map((c) => c.args.input);

describe("MatchesScreen", () => {
  it("without matches says so and offers the first one", async () => {
    const { user } = await setup();
    expect(screen.getByRole("heading", { name: "Aún no hay partidos" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Añadir partido" }));
    expect(await form()).toBeInTheDocument();
  });

  it("adds a future match with its opponents, which has no result yet", async () => {
    const { user, backend, plan, week } = await setup();
    await user.click(screen.getByRole("button", { name: "Añadir partido" }));
    await form();
    set("Día", "2026-12-12");
    expect(screen.queryByRole("group", { name: "Resultado (opcional)" })).toBeNull();
    expect(screen.getByText("El resultado se añade desde el día del partido.")).toBeInTheDocument();
    set("Hora (opcional)", "10:00");
    await user.type(screen.getByLabelText("Rivales (opcional)"), "Ana y Luis");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const next = await screen.findByRole("region", { name: "Próximos" });
    expect(within(next).getByRole("button")).toHaveTextContent("Contra Ana y LuisSábado 12 de diciembre, 10:00");
    expect(inputs(backend)).toEqual([{ calendar_entry_id: null, date: "2026-12-12", start_min: 600, duration_min: 90, opponents: "Ana y Luis", description: null, result: null }]);
    expect(plan.state.entries.at(-1)).toMatchObject({ title: "Pádel", date: "2026-12-12" });
    expect(week.state.islands).toHaveLength(1);
    await waitFor(() => expect(screen.getByRole("heading", { level: 1, name: "Partidos" })).toHaveFocus());
  });

  it("adds a past match with everything about it", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("button", { name: "Añadir partido" }));
    await form();
    set("Día", "2026-12-01");
    await user.type(screen.getByLabelText("Rivales (opcional)"), "Ana y Luis");
    await user.type(screen.getByLabelText("Descripción (opcional)"), "Pista 3");
    games(1, "6", "4");
    games(2, "6", "3");
    expect(screen.getByText("Quién ganó sale de los sets.")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const row = within(await screen.findByRole("region", { name: "Jugados" })).getByRole("button");
    for (const t of ["Contra Ana y Luis", "Pista 3", "Ganado", "6-4 6-3"]) expect(row).toHaveTextContent(t);
  });

  it("asks for the result of a past match and takes it later", async () => {
    const { user, plan } = await setup([{ date: "2026-12-07", opponents: "Ana y Luis" }]);
    const row = section("Falta el resultado").getByRole("button", { name: /Añadir resultado/ });
    expect(row).not.toHaveTextContent(/Ganado|Perdido/);
    await user.click(row);
    await form();
    expect(screen.getByLabelText("Rivales (opcional)")).toHaveValue("Ana y Luis");
    games(1, "6", "4");
    games(2, "3", "6");
    games(3, "7", "5");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(within(await screen.findByRole("region", { name: "Jugados" })).getByRole("button")).toHaveTextContent("Ganado6-4 3-6 7-5");
    expect(screen.queryByRole("region", { name: "Falta el resultado" })).toBeNull();
    expect(plan.state.entries.at(-1)!.status).toBe("completed");
  });

  it("takes only how it ended, and removes it again", async () => {
    const { user, backend } = await setup([{ date: "2026-12-07" }]);
    await user.click(screen.getByRole("button", { name: /Añadir resultado/ }));
    await form();
    await user.click(screen.getByRole("button", { name: "Perdido" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const played = await screen.findByRole("region", { name: "Jugados" });
    expect(inputs(backend)[0]).toMatchObject({ result: { outcome: "lost", sets: [] } });
    await user.click(within(played).getByRole("button", { name: /Perdido/ }));
    await form();
    await user.click(screen.getByRole("button", { name: "Quitar el resultado" }));
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("region", { name: "Falta el resultado" })).toBeInTheDocument();
  });

  it("rejects half a set on its own field", async () => {
    const { user, backend } = await setup([{ date: "2026-12-07" }]);
    await user.click(screen.getByRole("button", { name: /Añadir resultado/ }));
    await form();
    games(1, "6", "4");
    games(2, "6", "");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe los juegos de las dos parejas en el set 2.");
    expect(screen.getByLabelText("Set 2, rivales")).toBeInvalid();
    expect(screen.getByLabelText("Set 2, vosotros")).toBeValid();
    expect(backend.callsTo("save_padel_match")).toHaveLength(0);
  });

  it("shows what Rust rejects and keeps what was typed", async () => {
    const { user } = await setup([{ date: "2026-12-12" }], {
      save_padel_match: () => {
        throw { kind: "validation", field: "opponents", message: "Los rivales admiten como máximo 120 caracteres." };
      },
    });
    await user.click(section("Próximos").getByRole("button"));
    await form();
    set("Rivales (opcional)", "Ana");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Los rivales admiten como máximo 120 caracteres.");
    expect(screen.getByLabelText("Rivales (opcional)")).toHaveValue("Ana");
  });

  it("orders what is next by date and what was played from the last one", async () => {
    const won = { outcome: "won" as const, sets: [] };
    await setup([
      { date: "2026-12-20", opponents: "C" },
      { date: "2026-12-12", opponents: "B" },
      { date: "2026-11-02", opponents: "D", result: won },
      { date: "2026-12-01", opponents: "E", result: won },
    ]);
    const names = (s: string) => section(s).getAllByText(/^Contra /).map((e) => e.textContent);
    expect(names("Próximos")).toEqual(["Contra B", "Contra C"]);
    expect(names("Jugados")).toEqual(["Contra E", "Contra D"]);
  });

  it("deletes a match only after asking", async () => {
    const { user, plan, backend } = await setup([{ date: "2026-12-01", start_min: 600, result: { outcome: "draw", sets: [] } }]);
    const before = plan.state.entries.length;
    await user.click(section("Jugados").getByRole("button", { name: /Empate/ }));
    await form();
    await user.click(screen.getByRole("button", { name: "Borrar" }));
    expect(backend.callsTo("delete_padel_match")).toHaveLength(0);
    await user.click(within(screen.getByRole("alertdialog", { name: "Confirmar borrar" })).getByRole("button", { name: "Borrar partido" }));
    expect(await screen.findByRole("heading", { name: "Aún no hay partidos" })).toBeInTheDocument();
    expect(plan.state.entries).toHaveLength(before - 1);
  });
});
