import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Graph } from "../../../ipc/bindings/learn/Graph";
import type { GraphFilter } from "../../../ipc/bindings/learn/GraphFilter";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY, SAMPLE } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { keyOf } from "./graph";
import { MapTab } from "./MapTab";

// The drawing needs a canvas. Here, a button for each node: what is tested is what it gets.
vi.mock("./MapCanvas", () => ({
  default: ({ graph, selected, onSelect }: { graph: Graph; selected: string | null; onSelect: (key: string | null) => void }) => (
    <div aria-label="Dibujo" role="group">
      {graph.nodes.map((n) => (
        <button key={keyOf(n)} type="button" aria-pressed={selected === keyOf(n)} onClick={() => onSelect(keyOf(n))}>
          {n.title}
        </button>
      ))}
    </div>
  ),
}));

const EMPTY: Graph = { nodes: [], edges: [], truncated: false, totalNodes: 0 };
/** The part of the map that the user made. */
const own = (): Graph => {
  const edges = TOOLS.map.edges.filter((e) => e.origin === "manual");
  const nodes = TOOLS.map.nodes.filter((n) => edges.some((e) => keyOf(e.from) === keyOf(n) || keyOf(e.to) === keyOf(n)));
  return { nodes, edges, truncated: false, totalNodes: nodes.length };
};
const idOf = (title: string) => SAMPLE.hits.find((h) => h.title === title)!.id;

async function open(handlers?: Handlers) {
  const b = learnBackend(handlers);
  const on = { onCards: vi.fn(), onOpenCard: vi.fn(), onOpenSource: vi.fn() };
  render(<MapTab state={LEARN_READY} refresh={0} {...on} />);
  await waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
  return { ...b, ...on, asked: () => b.backend.callsTo("learn_get_map").at(-1)!.args.filter as GraphFilter };
}

describe("Map", () => {
  it("opens with a part that can be read, not with everything", async () => {
    await open();
    const drawing = await screen.findByRole("group", { name: "Dibujo" });
    expect(TOOLS.map.nodes.length).toBeGreaterThan(24);
    expect(within(drawing).getAllByRole("button")).toHaveLength(own().nodes.length);
    expect(screen.getByRole("combobox", { name: "Qué parte del mapa" })).toHaveDisplayValue("Lo que has conectado tú");
  });

  it("shows what the chosen card is connected with and opens its sheet", async () => {
    const { user, onOpenCard } = await open();
    await user.click(within(await screen.findByRole("group", { name: "Dibujo" })).getByRole("button", { name: "Código de Hammurabi" }));
    const chosen = screen.getByRole("complementary", { name: "Lo que has elegido" });
    expect(within(chosen).getByRole("heading", { name: "Código de Hammurabi" })).toBeInTheDocument();
    expect(within(chosen).getByText(/^Ocurrió antes que/)).toHaveTextContent("Ciro II el GrandeTrece siglos antes");
    await user.click(within(chosen).getByRole("button", { name: "Abrir la ficha" }));
    expect(onOpenCard).toHaveBeenCalledWith(idOf("Código de Hammurabi"));
    // From one to the next, along its connections.
    await user.click(within(chosen).getByRole("button", { name: "Ciro II el Grande" }));
    expect(within(chosen).getByText(/^Ocurrió después de/)).toBeInTheDocument();
    expect(within(chosen).getByText(/^Influyó en/)).toHaveTextContent("Darío I");
  });

  it("the list has the same cards and connections as the drawing", async () => {
    const { user } = await open();
    await user.selectOptions(screen.getByRole("combobox", { name: "Qué parte del mapa" }), "El mapa entero");
    const drawing = await screen.findByRole("group", { name: "Dibujo" });
    await waitFor(() => expect(within(drawing).getAllByRole("button")).toHaveLength(TOOLS.map.nodes.length));
    await user.click(screen.getByRole("button", { name: "Lista" }));
    const list = screen.getByRole("list", { name: "Conexiones" });
    const names = new Set(within(list).getAllByRole("button").map((b) => b.textContent));
    expect(names).toEqual(new Set(TOOLS.map.nodes.map((n) => n.title)));
    expect(within(list).getAllByRole("listitem").filter((li) => !li.textContent!.includes("no tiene conexiones"))).toHaveLength(TOOLS.map.edges.length);
    expect(within(list).getAllByText("Conexión tuya")).toHaveLength(own().edges.length);
    await user.click(within(list).getAllByRole("button", { name: "Código de Hammurabi" })[0]!);
    expect(screen.getByRole("button", { name: "Abrir la ficha" })).toBeInTheDocument();
  });

  it("filters by theme, by topic and around a card", async () => {
    const { user, asked } = await open();
    await user.click(screen.getByRole("button", { name: "Historia" }));
    await waitFor(() => expect(asked()).toMatchObject({ domainId: "history", origin: "manual" }));
    const part = screen.getByRole("combobox", { name: "Qué parte del mapa" });
    await user.selectOptions(part, `topic-${TOOLS.organization.topics.find((t) => t.name === "Egipto")!.id}`);
    await waitFor(() => expect(asked()).toMatchObject({ domainId: "history", center: { kind: "topic" } }));
    await user.selectOptions(part, "Lo que has conectado tú");
    await user.click(within(await screen.findByRole("group", { name: "Dibujo" })).getByRole("button", { name: "Darío I" }));
    await user.click(screen.getByRole("button", { name: "Ver a su alrededor" }));
    await waitFor(() => expect(asked()).toMatchObject({ center: { kind: "card", id: idOf("Darío I") }, hops: 2 }));
    expect(await screen.findByRole("option", { name: "Alrededor de «Darío I»" })).toBeInTheDocument();
  });

  it("without connections it explains how to make the first one", async () => {
    const { user, onCards } = await open({ learn_get_map: () => EMPTY });
    expect(screen.getByRole("heading", { name: "Todavía no hay conexiones" })).toBeInTheDocument();
    expect(screen.getByText(/pulsa «Conectar con otra»/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ir a tus tarjetas" }));
    expect(onCards).toHaveBeenCalled();
  });

  it("says that it does not fit instead of drawing a piece without a word", async () => {
    await open({ learn_get_map: () => ({ ...EMPTY, truncated: true, totalNodes: 900 }) });
    expect(screen.getByText(/^Son 900 elementos y no caben a la vez/)).toBeInTheDocument();
  });
});
