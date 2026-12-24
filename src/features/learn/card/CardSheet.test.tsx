import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { GraphLinkInput } from "../../../ipc/bindings/learn/GraphLinkInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY, SAMPLE } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { CardLayer } from "../CardLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const idOf = (title: string) => SAMPLE.hits.find((h) => h.title === title)!.id;
const LAWS = "Código de Hammurabi";

async function open(title = LAWS, handlers?: Handlers) {
  const b = learnBackend(handlers);
  const on = { onOpenCard: vi.fn(), onStudy: vi.fn(), onClose: vi.fn() };
  const show = async (t: string) => {
    const view = render(<CardLayer id={idOf(t)} state={LEARN_READY} {...on} />);
    await screen.findByRole("dialog", { name: t });
    return view;
  };
  return { ...b, ...on, show, view: await show(title) };
}

describe("Questions of a card", () => {
  const list = () => screen.findByText(`Con qué se pregunta (${TOOLS.questions.length})`);

  it("shows them, and tells the ones of the user", async () => {
    const { user } = await open();
    await user.click(await list());
    expect(screen.getByText("¿Qué castigaba el código?").closest("li")).toHaveTextContent("Recordar qué significa, tuya");
    expect(screen.getByText(/^Ordena cronológicamente/).closest("li")).not.toHaveTextContent("tuya");
  });

  it("adds one with its answer", async () => {
    const { user, backend } = await open();
    await user.click(await list());
    await user.click(button("Añadir una pregunta"));
    expect(screen.getByRole("textbox", { name: "Pregunta" })).toHaveFocus();
    await user.keyboard("¿Dónde está la estela?");
    await user.selectOptions(screen.getByRole("combobox", { name: "Cómo se responde" }), "Se elige entre varias");
    await user.type(screen.getByRole("textbox", { name: "Respuesta" }), "En el Louvre");
    await user.type(screen.getByRole("textbox", { name: "Las que no son, una en cada línea" }), "En Bagdad{Enter}En Berlín");
    await user.click(button("Guardar la pregunta"));
    expect(await screen.findByText(`Con qué se pregunta (${TOOLS.questions.length + 1})`)).toBeInTheDocument();
    expect(screen.getByText("¿Dónde está la estela?").closest("li")).toHaveTextContent("Reconocerla, tuya");
    expect(backend.callsTo("learn_save_card_question")[0]!.args).toMatchObject({
      cardId: idOf(LAWS),
      id: null,
      input: { questionType: "multiple_choice", knowledgeState: "recognition", options: ["En el Louvre", "En Bagdad", "En Berlín"] },
    });
  });

  it("keeps what one checks when only its words change, and stops asking another", async () => {
    const { user, backend, tools } = await open();
    await user.click(await list());
    const [first, second] = TOOLS.questions;
    await user.click(button(`Cambiar la pregunta «${first!.prompt}»`));
    // A question of the app that is not one of the two simple ways keeps its own.
    expect(screen.queryByRole("combobox", { name: "Cómo se responde" })).not.toBeInTheDocument();
    await user.type(screen.getByRole("textbox", { name: "Pregunta" }), " Dilo");
    await user.click(button("Guardar la pregunta"));
    await waitFor(() => expect(backend.callsTo("learn_save_card_question")).toHaveLength(1));
    expect(backend.callsTo("learn_save_card_question")[0]!.args).toMatchObject({ id: first!.id, input: { questionType: first!.questionType, knowledgeState: first!.knowledgeState, prompt: `${first!.prompt} Dilo` } });
    await user.click(await screen.findByRole("button", { name: `Dejar de preguntar «${second!.prompt}»` }));
    expect(await screen.findByText(`Con qué se pregunta (${TOOLS.questions.length - 1})`)).toBeInTheDocument();
    expect(tools.questions.find((q) => q.id === second!.id)!.archivedAt).not.toBeNull();
  });
});

describe("Use of a card in real life", () => {
  it("is written down with its day, and corrected without losing it", async () => {
    const { user, backend } = await open();
    await user.click(button("La he usado"));
    await user.keyboard("Lo conté en una reunión");
    await user.selectOptions(screen.getByRole("combobox", { name: "Dónde" }), "En el trabajo o en la calle");
    const day = screen.getByLabelText("Qué día");
    await user.clear(day);
    await user.type(day, "2026-12-09");
    await user.click(button("Guardar"));
    expect(await screen.findByText("Cuándo la has usado (1)")).toBeInTheDocument();
    expect(screen.getByText("Lo conté en una reunión").closest("li")).toHaveTextContent("9 de diciembre de 2026, en el trabajo o en la calle");
    await user.click(button("Corregir «Lo conté en una reunión»"));
    await user.type(screen.getByRole("textbox", { name: "Qué pasó" }), " con clientes");
    await user.click(button("Guardar"));
    expect(await screen.findByText("Lo conté en una reunión con clientes")).toBeInTheDocument();
    expect(screen.getByText("Cuándo la has usado (1)")).toBeInTheDocument();
    const [first, second] = backend.callsTo("learn_record_card_use").map((c) => c.args.input);
    expect(first).toMatchObject({ itemId: idOf(LAWS), kind: "real_world", occurredOn: "2026-12-09", correctsId: null });
    expect(second).toMatchObject({ correctsId: expect.any(Number) as number });
  });

  it("counts as use, not as recall", async () => {
    await open(LAWS, { learn_get_card: () => TOOLS.used });
    expect(screen.getByText(/^La has usado\. Te falta recordarla sin mirar\./)).toBeInTheDocument();
  });
});

describe("Connections of a card", () => {
  it("says them from each side, and leads to the other card", async () => {
    const { user, onOpenCard, show, view } = await open();
    const mine = await screen.findByRole("region", { name: "Conexiones" });
    expect(await within(mine).findByText(/^Ocurrió antes que/)).toHaveTextContent("Ciro II el GrandeTrece siglos antes");
    await user.click(button("Ciro II el Grande"));
    expect(onOpenCard).toHaveBeenCalledWith(idOf("Ciro II el Grande"));
    view.unmount();
    await show("Ciro II el Grande");
    expect(await screen.findByText(/^Ocurrió después de/)).toHaveTextContent(LAWS);
    expect(screen.getByText(/^Influyó en/)).toHaveTextContent("Darío I");
  });

  it("connects with a card of another theme, the way round that the user says", async () => {
    const { user, backend, show, view } = await open();
    await user.click(button("Conectar con otra"));
    await user.type(screen.getByRole("searchbox", { name: "Con cuál" }), "decoro");
    await user.click(await screen.findByRole("button", { name: /^Decoro/ }));
    await user.selectOptions(screen.getByRole("combobox", { name: `«${LAWS}»…` }), "Tiene como ejemplo");
    await user.type(screen.getByRole("textbox", { name: "Por qué (si quieres)" }), "Cada cosa en su sitio");
    await user.click(button("Guardar la conexión"));
    expect(await screen.findByText(/^Tiene como ejemplo/)).toHaveTextContent("Decoro");
    const input = backend.callsTo("learn_create_link")[0]!.args.input as GraphLinkInput;
    expect(input).toEqual({ from: { kind: "card", id: idOf("Decoro") }, to: { kind: "card", id: idOf(LAWS) }, relationType: "example_of", explanation: "Cada cosa en su sitio" });
    view.unmount();
    await show("Decoro");
    expect(await screen.findByText(/^Es un ejemplo de/)).toHaveTextContent(LAWS);
  });

  it("says that it already exists", async () => {
    const { user } = await open(LAWS, { learn_create_link: () => { throw { kind: "validation", field: "relationType", message: "Esa relación ya existe" }; } });
    await user.click(button("Conectar con otra"));
    await user.type(screen.getByRole("searchbox", { name: "Con cuál" }), "ciro");
    await user.click(await screen.findByRole("button", { name: /^Ciro II/ }));
    await user.click(button("Guardar la conexión"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Esa relación ya existe");
    expect(button("Guardar la conexión")).toBeEnabled();
  });

  it("changes one and removes it", async () => {
    const { user, backend } = await open();
    await user.click(await screen.findByRole("button", { name: "Cambiar la conexión con Ciro II el Grande" }));
    await user.selectOptions(screen.getByRole("combobox", { name: `«${LAWS}»…` }), "Influyó en");
    await user.click(button("Guardar la conexión"));
    await waitFor(() => expect(backend.callsTo("learn_update_link")[0]?.args).toMatchObject({ id: 1, input: { relationType: "influenced_by", explanation: "Trece siglos antes", reverse: true } }));
    await user.click(await screen.findByRole("button", { name: "Quitar la conexión con Ciro II el Grande" }));
    await waitFor(() => expect(screen.queryByRole("heading", { name: "Se conecta con" })).not.toBeInTheDocument());
  });
});
