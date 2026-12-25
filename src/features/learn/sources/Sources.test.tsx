import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { SaveCardInput } from "../../../ipc/bindings/learn/SaveCardInput";
import type { SaveSourceInput } from "../../../ipc/bindings/learn/SaveSourceInput";
import type { SourceSheet } from "../../../ipc/bindings/learn/SourceSheet";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { LibraryScreen } from "../LibraryScreen";
import { SourceForm } from "./SourceForm";
import { SourceLayer } from "./SourceLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const [BOOK, VIDEO, ARTICLE] = TOOLS.sheets as [SourceSheet, SourceSheet, SourceSheet];

describe("Sources", () => {
  const open = async (handlers?: Handlers) => {
    const b = learnBackend(handlers);
    const onOpen = vi.fn();
    render(<LibraryScreen state={LEARN_READY} refresh={0} tab="sources" onOpen={onOpen} />);
    await waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
    return { ...b, onOpen };
  };

  it("lists the user's apart from the ones of the topics, and finds them", async () => {
    const { user, backend, onOpen } = await open();
    expect(button(/^SPQR/)).toHaveTextContent("Libro, Mary Beard, 1 cita");
    expect(button(/^The history of English/)).toHaveTextContent("Vídeo, Un canal de historia, 1 marca");
    await user.type(screen.getByRole("searchbox", { name: "Buscar una fuente" }), "beard");
    await waitFor(() => expect(screen.queryByText("The history of English")).not.toBeInTheDocument());
    await user.click(button(/^SPQR/));
    expect(onOpen).toHaveBeenCalledWith({ kind: "source", id: 35 });
    await user.clear(screen.getByRole("searchbox"));
    await user.click(button("De los temas"));
    expect(await screen.findByText("Las fuentes de los temas llegan con sus tarjetas.")).toBeInTheDocument();
    expect(backend.callsTo("learn_list_sources").at(-1)!.args.filter).toMatchObject({ scope: "bundled" });
  });

  it("creates a book with its author and its main ideas, and opens it", async () => {
    const { user, backend, onOpen, tools } = await open();
    await user.click(button("Nueva fuente"));
    const form = await screen.findByRole("dialog", { name: "Nueva fuente" });
    expect(within(form).getByLabelText("Título")).toHaveFocus();
    await user.type(within(form).getByLabelText("Título"), "Sapiens");
    await user.type(within(form).getByLabelText("Autor"), "Yuval Noah Harari");
    await user.type(within(form).getByLabelText("Ideas principales"), "Una{Enter} {Enter}Dos");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(onOpen).toHaveBeenCalledWith({ kind: "source", id: tools.sheets.at(-1)!.detail.source.id }));
    const input = backend.callsTo("learn_save_source")[0]!.args.input as SaveSourceInput;
    expect(input).toMatchObject({ id: null, video: null, content: { kind: "book", title: "Sapiens", author: "Yuval Noah Harari", mainConcepts: ["Una", "Dos"], mediaKind: "" } });
  });

  it("with a link that is not of the web, it says so and does not save", async () => {
    const { user, tools } = await open();
    await user.click(button("Nueva fuente"));
    await user.type(await screen.findByLabelText("Título"), "Un fichero");
    await user.type(screen.getByLabelText("Enlace"), "file:///etc/passwd");
    await user.click(button("Guardar"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Solo se admiten enlaces web (http o https)");
    expect(tools.sheets).toHaveLength(3);
  });

  it("a video of the computer is chosen in the dialog of the system and travels as a number", async () => {
    const { backend, user } = learnBackend();
    const onSaved = vi.fn();
    render(<SourceForm onSaved={onSaved} onClose={vi.fn()} />);
    await user.selectOptions(screen.getByLabelText("Qué es"), "Vídeo");
    await user.type(screen.getByLabelText("Título"), "Mi charla");
    await user.click(button("En este ordenador"));
    await user.click(button("Guardar"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Elige el fichero del vídeo.");
    await user.click(button("Elegir el vídeo"));
    expect(await screen.findByText("charla.mp4")).toBeInTheDocument();
    await user.click(button("Guardar"));
    await waitFor(() => expect(onSaved).toHaveBeenCalled());
    const input = backend.callsTo("learn_save_source")[0]!.args.input as SaveSourceInput;
    expect(input.video).toEqual({ kind: "other", duration: "", language: "", place: { at: "chosen", choice: 1 } });
    expect(input.content.url).toBe("");
  });
});

describe("Source", () => {
  const open = async (sheet: SourceSheet, handlers?: Handlers) => {
    const b = learnBackend(handlers);
    const on = { onOpenCard: vi.fn(), onWatch: vi.fn(), onOpenWatched: vi.fn(), onClose: vi.fn() };
    render(<SourceLayer id={sheet.detail.source.id} state={LEARN_READY} {...on} />);
    await screen.findByRole("dialog", { name: sheet.detail.source.title });
    return { ...b, ...on };
  };
  const part = (name: string) => screen.getByRole("region", { name });

  it("keeps a quote with its chapter and page, and what is taken away can come back", async () => {
    const { user, backend } = await open(BOOK);
    await user.click(screen.getByText("Añadir una cita"));
    const quotes = part("Citas");
    await user.type(within(quotes).getByLabelText("Texto, tal como está escrito"), "La ciudadanía era una promesa.");
    await user.type(within(quotes).getByLabelText("Capítulo"), "7");
    await user.type(within(quotes).getByLabelText("Página"), "212");
    await user.click(within(quotes).getByRole("button", { name: "Guardar la cita" }));
    const quote = await within(quotes).findByText("La ciudadanía era una promesa.", { selector: "blockquote" });
    expect(quote.closest("li")).toHaveTextContent("capítulo 7, página 212");
    await user.click(within(quote.closest("li")!).getByRole("button", { name: /^Quitar/ }));
    await user.click(await within(quotes).findByText("Quitadas (1)"));
    await user.click(within(quotes).getByRole("button", { name: /^Recuperar «La ciudadanía/ }));
    await waitFor(() => expect(within(quotes).queryByText("Quitadas (1)")).not.toBeInTheDocument());
    expect(backend.callsTo("learn_set_source_part_archived").map((c) => c.args.archived)).toEqual([true, false]);
  });

  it("puts a mark in its place and opens the video there; an impossible one is refused", async () => {
    const { user, onWatch, tools } = await open(VIDEO);
    const marks = part("Marcas");
    await user.click(within(marks).getByText("Añadir una marca"));
    await user.type(within(marks).getByLabelText("Minuto"), "12:75");
    await user.click(within(marks).getByRole("button", { name: "Guardar la marca" }));
    expect(await within(marks).findByRole("alert")).toHaveTextContent("Formato no válido: usa MM:SS o HH:MM:SS");
    expect(tools.sheets[1]!.detail.timestamps).toHaveLength(1);
    await user.clear(within(marks).getByLabelText("Minuto"));
    await user.type(within(marks).getByLabelText("Minuto"), "1:15");
    await user.type(within(marks).getByLabelText("Título"), "Los anglos");
    await user.click(within(marks).getByRole("button", { name: "Guardar la marca" }));
    await within(marks).findByText("1:15 Los anglos");
    expect(within(marks).getAllByRole("listitem").map((li) => li.querySelector("b")!.textContent)).toEqual(["1:15 Los anglos", "2:30 Los normandos"]);
    await user.click(within(marks).getByRole("button", { name: "Ver desde 1:15" }));
    expect(onWatch).toHaveBeenCalledWith(36, 75);
  });

  it("shows a transcript with its minutes and its gaps, and a piece becomes a quote", async () => {
    const { user, backend } = await open(VIDEO);
    const said = part("Transcripción");
    await user.click(within(said).getByText("Subtítulos (3 trozos)"));
    expect(within(said).getByText("Le faltan trozos: se marcan donde están.")).toBeInTheDocument();
    expect(within(said).getAllByRole("listitem")[2]).toHaveTextContent(/2:00.*Printing fixed the spelling\./);
    await user.click(within(said).getByRole("checkbox", { name: /Then the Normans arrived/ }));
    await user.click(within(said).getByRole("button", { name: "Guardar lo elegido como cita" }));
    expect(await within(said).findByRole("status")).toHaveTextContent("Guardado como cita, con su propuesta de tarjeta.");
    expect(within(part("Citas")).getByText("Then the Normans arrived.").closest("li")).toHaveTextContent("minuto 0:05");
    expect(backend.callsTo("learn_quote_transcript")[0]!.args).toMatchObject({ sourceId: 36, ordinals: [TOOLS.sheets[1]!.transcripts[0]!.segments[1]!.ordinal] });
  });

  it("a transcript that is too big is refused and nothing is kept", async () => {
    const { user } = await open(VIDEO, {
      learn_pick_transcript: () => {
        throw { kind: "validation", field: "body", message: "El fichero es demasiado grande." };
      },
    });
    const said = part("Transcripción");
    await user.click(within(said).getByText("Añadir otra transcripción"));
    await user.click(within(said).getByRole("button", { name: "Elegir un fichero" }));
    expect(await within(said).findByRole("alert")).toHaveTextContent("El fichero es demasiado grande.");
    expect(within(said).getAllByText(/trozos\)$/)).toHaveLength(1);
  });

  it("creates a card only when its proposal is reviewed, and keeps the page", async () => {
    const { user, backend, onOpenCard } = await open(BOOK);
    const cards = part("Tarjetas de esta fuente");
    const proposals = within(cards).getByRole("list", { name: "Propuestas" });
    expect(within(proposals).getAllByRole("listitem")).toHaveLength(3);
    expect(backend.callsTo("learn_save_card")).toHaveLength(0);
    await user.click(within(within(proposals).getByText("Cita (p. 40)").closest("li")!).getByRole("button", { name: /^Revisar/ }));
    const form = await screen.findByRole("dialog", { name: "Nueva tarjeta" });
    await user.click(await within(form).findByRole("button", { name: "Guardar" }));
    const made = await within(cards).findByRole("button", { name: /página 40$/ });
    expect((backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput).origin).toEqual({ from: "proposal", id: 3 });
    expect(within(cards).getByRole("list", { name: "Propuestas" }).children).toHaveLength(2);
    await user.click(made);
    expect(onOpenCard).toHaveBeenCalledWith(expect.any(Number));
  });

  it("proposing again brings only what is new, and the discarded stay discarded", async () => {
    const { user, tools } = await open(BOOK);
    const cards = part("Tarjetas de esta fuente");
    await user.click(within(cards).getByRole("button", { name: "Descartar «Roma creció por alianzas»" }));
    expect(await within(cards).findByText("Descartadas (1)")).toBeInTheDocument();
    tools.sheets[0]!.detail.source.mainConcepts.push("El Senado aconsejaba");
    await user.click(within(cards).getByRole("button", { name: "Proponer tarjetas" }));
    expect(await within(cards).findByText("1 propuesta nueva.")).toBeInTheDocument();
    expect(within(cards).getByRole("button", { name: "Revisar «El Senado aconsejaba»" })).toBeInTheDocument();
    expect(within(cards).getByText("Descartadas (1)")).toBeInTheDocument();
    await user.click(within(cards).getByRole("button", { name: "Proponer tarjetas" }));
    expect(await within(cards).findByText(/^Nada nuevo que proponer\./)).toBeInTheDocument();
  });

  it("is added to a card the user already has", async () => {
    const { user, backend } = await open(ARTICLE);
    const cards = part("Tarjetas de esta fuente");
    await user.click(within(cards).getByText("Añadirla a una tarjeta que ya tienes"));
    await user.type(within(cards).getByRole("searchbox"), "hammurabi");
    await user.click(await within(cards).findByRole("button", { name: /^Código de Hammurabi/ }));
    expect(await within(cards).findByRole("button", { name: /^Código de Hammurabi/ })).toBeInTheDocument();
    expect(backend.callsTo("learn_link_source")[0]!.args.input).toMatchObject({ sourceId: 37, itemId: 47 });
  });

  it("opens its link in the browser only when asked", async () => {
    const { user, backend } = await open(ARTICLE);
    expect(backend.callsTo("learn_open_source")).toHaveLength(0);
    expect(document.querySelector("iframe, img, video, a[href]")).toBeNull();
    await user.click(button("Abrir en el navegador"));
    expect(backend.callsTo("learn_open_source")[0]!.args).toEqual({ id: 37, markId: null });
  });

  it("is archived, never deleted", async () => {
    const { user } = await open(ARTICLE);
    expect(screen.queryByRole("button", { name: "Borrar" })).not.toBeInTheDocument();
    await user.click(button("Archivar"));
    expect(await screen.findByText("Artículo, archivada")).toBeInTheDocument();
    expect(button("Recuperar")).toBeInTheDocument();
  });

  it("a video that is no longer where it was says its name and can be chosen again", async () => {
    const moved = structuredClone(VIDEO);
    moved.detail.source.url = "";
    moved.player!.youtubeId = null;
    Object.assign(moved.player!.video, { location: "local", fileName: "charla.mp4", fileExists: false });
    const { user, backend } = await open(VIDEO, { learn_get_source: () => moved });
    expect(screen.getByText("«charla.mp4» ya no está donde estaba.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ver y tomar notas" })).not.toBeInTheDocument();
    await user.click(button("Volver a elegirlo"));
    const form = await screen.findByRole("dialog", { name: "Editar fuente" });
    await user.click(within(form).getByRole("button", { name: "Elegir otro vídeo" }));
    await waitFor(() => expect(backend.callsTo("learn_pick_video")).toHaveLength(1));
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect((backend.callsTo("learn_save_source")[0]!.args.input as SaveSourceInput).video!.place).toEqual({ at: "chosen", choice: 1 }));
  });
});
