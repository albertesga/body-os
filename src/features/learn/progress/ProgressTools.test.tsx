import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { DomainAnalytics } from "../../../ipc/bindings/learn/DomainAnalytics";
import type { ProportionComparison } from "../../../ipc/bindings/learn/ProportionComparison";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { LearnProgressScreen } from "../ProgressScreen";
import { CompareLayer } from "./CompareLayer";
import { changeText } from "./figures";
import { MilestonesLayer } from "./MilestonesLayer";
import { ReportLayer, ReportsLayer } from "./ReportsLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });

describe("Suggestions", () => {
  async function open(handlers?: Handlers) {
    const b = learnBackend(handlers);
    const onOpen = vi.fn();
    render(<LearnProgressScreen refresh={0} onOpen={onOpen} />);
    return { ...b, onOpen, block: await screen.findByRole("region", { name: "Para seguir" }) };
  }

  it("are a few, each with the data that causes it and a button that does it", async () => {
    const { user, onOpen, block } = await open();
    expect(within(block).getAllByRole("listitem")).toHaveLength(3);
    const source = within(block).getByText(/^Vuelve a «Wikipedia \(es\): Revolución neolítica»/).closest("li")!;
    expect(source).toHaveTextContent("La tarjeta «Revolución neolítica» sale de ahí y todavía no tiene tu propia explicación.");
    await user.click(within(source).getByRole("button", { name: "Abrir la fuente" }));
    expect(onOpen).toHaveBeenCalledWith({ kind: "source", id: 1 });
    await user.click(within(block).getByRole("button", { name: "Practicar hablando" }));
    expect(onOpen).toHaveBeenCalledWith({ kind: "methods", domainId: "english" });
  });

  it("are left for a week or for good", async () => {
    const { user, backend, block } = await open();
    const [first, second] = TOOLS.suggestions.items;
    await user.click(within(block).getByRole("button", { name: `Dejar para dentro de una semana: ${first!.title}` }));
    await waitFor(() => expect(within(block).getAllByRole("listitem")).toHaveLength(2));
    await user.click(within(block).getByRole("button", { name: `Descartar: ${second!.title}` }));
    await waitFor(() => expect(within(block).getAllByRole("listitem")).toHaveLength(1));
    const [week, ever] = backend.callsTo("learn_put_off_suggestion").map((c) => c.args.input as { fingerprint: string; untilOn: string | null });
    expect(week).toMatchObject({ fingerprint: first!.fingerprint, untilOn: expect.stringMatching(/^\d{4}-\d{2}-\d{2}$/) as string });
    expect(ever).toMatchObject({ fingerprint: second!.fingerprint, untilOn: null });
  });

  it("without any, Avance does not show an empty block", async () => {
    learnBackend({ learn_get_suggestions: () => ({ items: [], more: 0, total: 0 }) });
    render(<LearnProgressScreen refresh={0} onOpen={vi.fn()} />);
    await screen.findByRole("region", { name: "Tus metas" });
    expect(screen.queryByRole("region", { name: "Para seguir" })).not.toBeInTheDocument();
  });
});

describe("Comparing with before", () => {
  const rate = (patch: Partial<ProportionComparison>): ProportionComparison => ({
    currentN: 60, currentSuccesses: 50, currentRate: 50 / 60, previousN: 60, previousSuccesses: 20, previousRate: 1 / 3, absoluteChange: 0.5, differenceInterval: { low: 0.33, high: 0.64 }, minObservations: 10, trend: "improvement", ...patch,
  });

  it("opens from the domain, with the figures of before", async () => {
    const { user, backend } = learnBackend();
    const onOpen = vi.fn();
    const view = render(<LearnProgressScreen refresh={0} onOpen={onOpen} />);
    await user.click(await screen.findByRole("button", { name: "Comparar Inglés con antes" }));
    expect(onOpen).toHaveBeenCalledWith({ kind: "compare", domainId: "english" });
    view.unmount();
    render(<CompareLayer state={LEARN_READY} domainId="english" onClose={vi.fn()} />);
    const recalled = (await screen.findByText("Recordado de un día para otro")).closest("li")!;
    expect(recalled).toHaveTextContent("56 de 78");
    expect(recalled).toHaveTextContent("Más o menos igual que antes, que fueron 23 de 42.");
    expect(screen.queryByText(/%/)).not.toBeInTheDocument();
    await user.click(button("7 días"));
    await waitFor(() => expect(backend.callsTo("learn_compare_periods").at(-1)!.args).toEqual({ domainId: "english", period: "d7" }));
  });

  it("only says that it changed with enough answers, always with both numbers", () => {
    expect(changeText(rate({}))).toBe("Mejor que antes, que fueron 20 de 60.");
    expect(changeText(rate({ trend: "decline", currentSuccesses: 10 }))).toBe("Menos que antes, que fueron 20 de 60.");
    expect(changeText(rate({ currentN: 4, currentSuccesses: 4, previousN: 4, previousSuccesses: 1, trend: "insufficient" }))).toMatch(/^Antes, 1 de 4\. Aún no se puede saber si ha cambiado/);
    expect(changeText(rate({ previousN: 0, previousSuccesses: 0, trend: "insufficient" }))).toBe("Antes no hay respuestas con las que comparar.");
  });

  it("something without data says so instead of a zero", async () => {
    const nothing: DomainAnalytics = { ...TOOLS.compare.humor!, practiceByDimension: [], rubrics: [], groups: [{ kind: "recall", title: "Recordado", indicators: [{ key: "recall_all", kind: "recall", label: "Recordado", description: "", unit: "% correcto", value: { type: "no_data" } }] }] };
    learnBackend({ learn_compare_periods: () => nothing });
    render(<CompareLayer state={LEARN_READY} domainId="humor" onClose={vi.fn()} />);
    expect(await screen.findByText("No hay datos de Humor en este periodo.")).toBeInTheDocument();
    expect(screen.queryByText(/\b0\b/)).not.toBeInTheDocument();
  });
});

describe("Reports", () => {
  it("prepares the one of a month or of a year, and keeps the old ones", async () => {
    const { user, backend } = learnBackend();
    const onOpen = vi.fn();
    render(<ReportsLayer onClose={vi.fn()} onOpen={onOpen} />);
    expect(await screen.findByRole("heading", { name: "Guardados" })).toBeInTheDocument();
    const when = screen.getByRole("combobox", { name: "De cuándo" });
    const [thisMonth] = within(when).getAllByRole<HTMLOptionElement>("option");
    await user.click(button("Preparar el informe"));
    await waitFor(() => expect(onOpen).toHaveBeenCalled());
    const [year, month] = thisMonth!.value.split("-").map(Number);
    expect(backend.callsTo("learn_make_report")[0]!.args).toEqual({ year, month });
    await user.selectOptions(when, String(year));
    await user.click(button("Preparar el informe"));
    await waitFor(() => expect(backend.callsTo("learn_make_report")[1]?.args).toEqual({ year, month: null }));
  });

  it("shows each theme apart, without a global score, and is saved to a file", async () => {
    const { user } = learnBackend();
    const onOpenCard = vi.fn();
    render(<ReportLayer id={1} state={LEARN_READY} onClose={vi.fn()} onOpenCard={onOpenCard} />);
    expect(await screen.findByRole("heading", { level: 1, name: /^Diciembre (de )?2026$/ })).toBeInTheDocument();
    for (const name of ["Inglés", "Historia", "Retórica", "Humor"]) expect(screen.getByRole("region", { name })).toBeInTheDocument();
    expect(screen.queryByText(/nota global|puntuación|%/i)).not.toBeInTheDocument();
    await user.click(button(/^Código de Hammurabi\s*Lo conté en la cena/));
    expect(onOpenCard).toHaveBeenCalledWith(47);
    await user.click(button("Guardarlo en un fichero"));
    expect(await screen.findByRole("status")).toHaveTextContent("Guardado como «informe-diciembre-2026.md».");
  });

  it("closing the dialog without choosing does not say that it was saved", async () => {
    const { user, backend } = learnBackend({ learn_export_report: () => null });
    render(<ReportLayer id={1} state={LEARN_READY} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    await user.click(await screen.findByRole("button", { name: "Guardarlo en un fichero" }));
    await waitFor(() => expect(backend.callsTo("learn_export_report")).toHaveLength(1));
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});

describe("Milestones", () => {
  const titles = () => within(document.querySelector<HTMLElement>(".moments")!).getAllByRole("listitem").map((li) => li.querySelector("b")!.textContent);

  it("puts the one of the user in its place among the ones of the data, and changes it", async () => {
    const { user, backend } = learnBackend();
    render(<MilestonesLayer state={LEARN_READY} onClose={vi.fn()} />);
    await screen.findByText("Primera sesión de estudio terminada");
    // The ones of the data can't be changed by hand.
    expect(screen.getAllByRole("button", { name: /^Cambiar/ })).toHaveLength(1);
    await user.click(button("Añadir un hito"));
    await user.keyboard("Conté mi primer chiste");
    const day = screen.getByLabelText("Cuándo");
    await user.clear(day);
    await user.type(day, "2026-11-20");
    await user.selectOptions(screen.getByRole("combobox", { name: "De qué" }), "Humor");
    await user.click(button("Guardar el hito"));
    await screen.findByText("Conté mi primer chiste");
    expect(titles().slice(-3)).toEqual(["Primera charla en inglés", "Conté mi primer chiste", "Primera sesión de estudio terminada"]);
    await user.click(button("Cambiar «Primera charla en inglés»"));
    await user.type(screen.getByRole("textbox", { name: "Qué pasó" }), " con clientes");
    await user.click(button("Guardar el hito"));
    expect(await screen.findByText("Primera charla en inglés con clientes")).toBeInTheDocument();
    expect(titles()).toHaveLength(5);
    expect(backend.callsTo("learn_add_milestone")[1]!.args.input).toMatchObject({ supersedes: 1 });
  });
});
