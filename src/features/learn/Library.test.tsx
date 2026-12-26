import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SaveCardInput } from "../../ipc/bindings/learn/SaveCardInput";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { FILMS, LEARN_READY, mockLearnState, SAMPLE } from "../../test/learnFixtures";
import { CardForm } from "./CardForm";
import { CardLayer } from "./CardLayer";
import { historicalText } from "./dates";
import { FilmLayer } from "./FilmLayer";
import { LibraryScreen } from "./LibraryScreen";

function backendOf(handlers: Parameters<typeof mockBackend>[1] = {}) {
  const learn = mockLearnState();
  return { learn, backend: mockBackend({ profile: PROFILE }, { ...learn.handlers, get_app_preferences: () => ({ online_videos: true }), ...handlers }), user: userEvent.setup() };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const idOf = (title: string) => SAMPLE.hits.find((h) => h.title === title)!.id;

describe("Library", () => {
  const open = async (handlers?: Parameters<typeof mockBackend>[1]) => {
    const b = backendOf(handlers);
    const onOpen = vi.fn();
    render(<LibraryScreen state={LEARN_READY} refresh={0} onOpen={onOpen} />);
    return { ...b, onOpen };
  };

  it("searches without accents and filters", async () => {
    const { user, backend, onOpen } = await open();
    expect(await screen.findByText(`${SAMPLE.hits.length} tarjetas`)).toBeInTheDocument();
    await user.type(screen.getByRole("searchbox", { name: "Buscar una tarjeta" }), "codigo de ham");
    await user.click(await screen.findByRole("button", { name: /Código de Hammurabi/ }));
    expect(onOpen).toHaveBeenCalledWith({ kind: "card", id: idOf("Código de Hammurabi") });
    await waitFor(() => expect(screen.getByText("1 tarjeta")).toBeInTheDocument());
    await user.clear(screen.getByRole("searchbox"));
    await user.click(button("Retórica"));
    await user.selectOptions(screen.getByRole("combobox", { name: "Qué sabes de ellas" }), "Las recuerdas");
    await user.selectOptions(screen.getByRole("combobox", { name: "De dónde vienen" }), "Creadas por ti");
    expect(await screen.findByText("Ninguna tarjeta con esa búsqueda.")).toBeInTheDocument();
    expect(backend.callsTo("learn_search_cards").at(-1)!.args.query).toMatchObject({ domainIds: ["rhetoric"], own: true, text: null, statuses: ["retrieved", "applied", "consolidating", "consolidated"] });
  });

  it("tells the archived ones apart, also when all of them are", async () => {
    const { user, learn, backend } = await open();
    const [first, ...rest] = learn.state.hits;
    first!.archivedAt = "2026-12-01T10:00:00Z";
    await user.click(screen.getByRole("checkbox", { name: "Archivadas" }));
    expect(await screen.findByText("1 tarjeta")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: new RegExp(`^${first!.title}.*Archivada`) })).toBeInTheDocument();
    for (const h of rest) h.archivedAt = "2026-12-01T10:00:00Z";
    await user.click(screen.getByRole("checkbox", { name: "Archivadas" }));
    expect(await screen.findByText("Todas tus tarjetas están archivadas")).toBeInTheDocument();
    await user.click(button("Ver las archivadas"));
    expect(await screen.findByText(`${rest.length + 1} tarjetas`)).toBeInTheDocument();
    await user.selectOptions(screen.getByRole("combobox", { name: "De dónde vienen" }), "De la app");
    await waitFor(() => expect(backend.callsTo("learn_search_cards").at(-1)!.args.query).toMatchObject({ own: false, onlyArchived: true }));
  });

  it("reads more cards page by page", async () => {
    const many = Array.from({ length: 70 }, (_, i) => ({ ...SAMPLE.hits[0]!, id: i + 1, title: `Tarjeta ${i + 1}` }));
    const { user } = await open({ learn_search_cards: (a) => ({ total: 70, items: many.slice((a.query as { offset: number }).offset, (a.query as { offset: number }).offset + 60) }) });
    await user.click(await screen.findByRole("button", { name: "Ver más" }));
    expect(await screen.findByText("Tarjeta 70")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Ver más" })).not.toBeInTheDocument();
  });

  it("brings the next page once, however many times it is asked for", async () => {
    const many = Array.from({ length: 70 }, (_, i) => ({ ...SAMPLE.hits[0]!, id: i + 1, title: `Tarjeta ${i + 1}` }));
    const page = (a: Record<string, unknown>) => {
      const from = (a.query as { offset: number }).offset;
      return new Promise((done) => setTimeout(() => done({ total: 70, items: many.slice(from, from + 60) }), 20));
    };
    const { user } = await open({ learn_search_cards: page });
    await user.dblClick(await screen.findByRole("button", { name: "Ver más" }));
    await screen.findByText("Tarjeta 70");
    await new Promise((r) => setTimeout(r, 40));
    expect(screen.getAllByText("Tarjeta 65")).toHaveLength(1);
  });

  it("empty, it explains what a card is and offers the first topic", async () => {
    const { user, onOpen } = await open({ learn_search_cards: () => ({ total: 0, items: [] }) });
    await user.click(await screen.findByRole("button", { name: /^Empezar por «Supervivencia/ }));
    expect(onOpen).toHaveBeenCalledWith({ kind: "topic", domainId: "english", moduleKey: "en-01-survival" });
  });

  it("creates an expression with its meaning and an example, and opens it", async () => {
    const { user, backend, onOpen } = await open();
    await user.click(button("Nueva tarjeta"));
    const form = await screen.findByRole("dialog", { name: "Nueva tarjeta" });
    await user.type(await within(form).findByLabelText("En inglés"), "to be on the fence");
    await user.type(within(form).getByLabelText("Qué significa"), "estar indeciso");
    await user.type(within(form).getByLabelText("Un ejemplo"), "I'm still on the fence.");
    await user.type(within(form).getByLabelText("Su traducción"), "Sigo indeciso.");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(onOpen).toHaveBeenCalledWith({ kind: "card", id: expect.any(Number) }));
    const { id, content } = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    expect(id).toBeNull();
    expect(content).toMatchObject({
      title: "to be on the fence", domainId: "english", shortDefinition: "estar indeciso", typeFields: { english_text: "to be on the fence", spanish_meaning: "estar indeciso" },
      examples: [{ id: null, kind: "example", text: "I'm still on the fence.", translation: "Sigo indeciso." }],
    });
    expect(SAMPLE.types.find((t) => t.id === content.cardTypeId)?.key).toBe("expression");
  });

  it("keeps what was typed when it cannot be saved", async () => {
    const { user } = await open();
    await user.click(button("Nueva tarjeta"));
    await user.type(await screen.findByLabelText("Qué significa"), "algo");
    await user.click(button("Guardar"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe un título.");
    expect(screen.getByLabelText("Qué significa")).toHaveValue("algo");
  });

  it("saves the date of an event, before Christ and approximate", async () => {
    const { user, backend } = await open();
    await user.click(button("Nueva tarjeta"));
    await user.selectOptions(await screen.findByLabelText("Tema"), "Historia");
    expect(screen.getByLabelText("Tipo")).toHaveDisplayValue("Acontecimiento");
    await user.type(screen.getByLabelText("Título"), "Batalla de Maratón");
    await user.click(screen.getByText("Más detalles"));
    const date = screen.getByRole("group", { name: "Fecha o rango" });
    await user.type(within(date).getByLabelText("Año"), "490");
    await user.click(within(date).getAllByRole("checkbox", { name: "a. C." })[0]!);
    await user.click(within(date).getByRole("checkbox", { name: "Es aproximada" }));
    await user.type(screen.getByLabelText("Causas"), "Primera{Enter}{Enter}Segunda");
    await user.click(button("Guardar"));
    await waitFor(() => expect(backend.callsTo("learn_save_card")).toHaveLength(1));
    const { content } = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    expect(content.typeFields).toEqual({ date: { start: { year: -490 }, precision: "year", certainty: "approximate" }, causes: ["Primera", "Segunda"] });
    expect(content.examples).toEqual([]);
  });
});

describe("Card", () => {
  const open = async (title: string, handlers?: Parameters<typeof mockBackend>[1]) => {
    const b = backendOf(handlers);
    render(<CardLayer id={idOf(title)} state={LEARN_READY} onClose={vi.fn()} onOpenCard={vi.fn()} onStudy={vi.fn()} />);
    await screen.findByRole("dialog", { name: title });
    return b;
  };

  it("says what is known of it, why, and when it comes back", async () => {
    const { user } = await open("Código de Hammurabi");
    const known = await screen.findByRole("region", { name: "Qué sabes de ella" });
    expect(within(known).getByRole("status")).toHaveTextContent(/^La recuerdas\. Te falta usarla\. Vuelve /);
    expect(within(known).getByText("Recordarla sin mirar").closest("li")).toHaveTextContent("✓ Sí");
    expect(within(known).getByText("Usarla").closest("li")).toHaveTextContent("Todavía no");
    await user.click(within(known).getByText(/^Se basa en/));
    expect(within(known).getAllByText(/^Preguntada, (acierto|a medias), /).length).toBeGreaterThan(0);
  });

  it("recognising it is not remembering it", async () => {
    const detail = structuredClone(SAMPLE.cards.find((c) => c.card.content.title === "Código de Hammurabi")!);
    detail.milestones.find((m) => m.key === "recalled")!.reached = false;
    await open("Código de Hammurabi", { learn_get_card: () => detail });
    const known = await screen.findByRole("region", { name: "Qué sabes de ella" });
    expect(within(known).getByRole("status")).toHaveTextContent(/^La reconoces\. Te falta recordarla sin mirar\./);
    expect(within(known).getByText("Reconocerla").closest("li")).toHaveTextContent("✓ Sí");
    expect(within(known).getByText("Recordarla sin mirar").closest("li")).toHaveTextContent("Todavía no");
  });

  it("one never studied says so", async () => {
    await open("Calambur");
    expect(await screen.findByText("Todavía no la has estudiado.")).toBeInTheDocument();
  });

  it("edits it, keeps the version before and goes back to it", async () => {
    const { user, backend } = await open("Calambur");
    const before = SAMPLE.cards.find((c) => c.card.content.title === "Calambur")!.card.content;
    await user.click(await screen.findByRole("button", { name: "Editar" }));
    const form = await screen.findByRole("dialog", { name: "Editar tarjeta" });
    const meaning = await within(form).findByLabelText("Qué es, en una frase");
    await user.clear(meaning);
    await user.type(meaning, "Juego de sílabas.");
    await user.click(within(form).getByRole("button", { name: "Guardar" }));
    expect(await screen.findByText("Juego de sílabas.")).toBeInTheDocument();
    const sent = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    // What the form does not show travels as it was.
    expect(sent.content).toEqual({ ...before, shortDefinition: "Juego de sílabas." });
    expect(sent.expectedVersion).toBe(1);
    await user.click(screen.getByText("Versiones anteriores"));
    await user.click(button("Volver a la versión 1"));
    expect(await screen.findByText(before.shortDefinition)).toBeInTheDocument();
    expect(backend.callsTo("learn_restore_card_version")[0]!.args).toEqual({ id: idOf("Calambur"), versionNo: 1, expectedVersion: 2 });
  });

  it("does not overwrite a card changed elsewhere", async () => {
    const { user, learn } = await open("Calambur");
    await user.click(await screen.findByRole("button", { name: "Editar" }));
    await screen.findByLabelText("Qué es, en una frase");
    const row = learn.state.cards.find((c) => c.card.id === idOf("Calambur"))!;
    row.card.currentVersion = 4;
    row.card.content = { ...row.card.content, shortDefinition: "Cambiada en otro sitio." };
    await user.click(button("Guardar"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Esta tarjeta ha cambiado mientras la editabas.");
    await user.click(button("Ver la tarjeta actual"));
    expect(await screen.findByText("Cambiada en otro sitio.")).toBeInTheDocument();
  });

  it("is a favourite, archived and recovered from its sheet", async () => {
    const { user, learn } = await open("Calambur");
    await user.click(await screen.findByRole("button", { name: "Marcar como favorita" }));
    expect(await screen.findByRole("button", { name: "★ Favorita" })).toHaveAttribute("aria-pressed", "true");
    await user.click(button("Archivar"));
    expect(await screen.findByRole("button", { name: "Recuperar" })).toBeInTheDocument();
    expect(learn.state.cards.find((c) => c.card.id === idOf("Calambur"))!.card.archivedAt).not.toBeNull();
  });

  it("reads the dates as the engine writes them", () => {
    const d = { start: { year: -490 }, precision: "year", certainty: "approximate" } as const;
    expect(historicalText(d)).toBe("c. 490 a. C.");
    expect(historicalText({ ...d, certainty: "disputed", start: { year: -264 }, end: { year: -146 } })).toBe("264 a. C.–146 a. C. (disputada)");
    expect(historicalText({ start: { year: 1492, month: 10, day: 12 }, precision: "day", certainty: "certain" })).toBe("12/10/1492");
  });

  it("offers a personal kind of card only in its domain", async () => {
    backendOf();
    render(<CardForm state={LEARN_READY} onSaved={vi.fn()} onClose={vi.fn()} />);
    const types = () => within(screen.getByLabelText("Tipo")).getAllByRole("option").map((o) => o.textContent);
    await screen.findByLabelText("Tipo");
    expect(types()).toContain("Idiom");
    await userEvent.selectOptions(screen.getByLabelText("Tema"), "Retórica");
    expect(types()).not.toContain("Idiom");
    expect(types()).toContain("Nota");
  });
});

describe("Documentaries", () => {
  afterEach(() => vi.restoreAllMocks());
  const openFilm = async (key: string, handlers?: Parameters<typeof mockBackend>[1]) => {
    const b = backendOf(handlers);
    const onStudy = vi.fn();
    render(<FilmLayer filmKey={key} state={LEARN_READY} onStudy={onStudy} onClose={vi.fn()} />);
    await screen.findByRole("dialog", { name: FILMS.find((f) => f.key === key)!.title });
    return { ...b, onStudy };
  };

  it("lists and filters them without asking for any player", async () => {
    const { user, backend } = backendOf();
    const onOpen = vi.fn();
    render(<LibraryScreen state={LEARN_READY} refresh={0} onOpen={onOpen} />);
    await user.click(button("Documentales"));
    expect(await screen.findByText(`${FILMS.length} títulos`)).toBeInTheDocument();
    await user.click(button("Historia"));
    await user.type(screen.getByRole("searchbox", { name: "Buscar un documental" }), "neandertales");
    await user.selectOptions(screen.getByRole("combobox", { name: "Duración" }), "De 30 a 60 min");
    await user.click(button(/^Los neandertales.*42 min, documental/));
    await user.click(button("Todo"));
    expect(button(/^Los neandertales.*Historia, 42 min, documental/)).toBeInTheDocument();
    expect(onOpen).toHaveBeenCalledWith({ kind: "film", key: "neandertales-dw" });
    expect(document.querySelector("iframe, img, video")).toBeNull();
    expect(backend.callsTo("learn_get_documentary_player")).toHaveLength(0);
  });

  it("plays it only when asked, and then offers its questions and its topic", async () => {
    const { user, backend, onStudy } = await openFilm("neandertales-dw", { learn_get_documentary_player: () => "http://127.0.0.1:4000/v/abc" });
    expect(document.querySelector("iframe")).toBeNull();
    expect(await screen.findByText(/en el canal de DW Documental, que recibirá tu dirección IP/)).toBeInTheDocument();
    await user.click(button(/^Ver «Los neandertales/));
    expect(await screen.findByTitle(/Los neandertales/)).toHaveAttribute("src", "http://127.0.0.1:4000/v/abc");
    expect(backend.callsTo("learn_get_documentary_player")[0]!.args).toEqual({ key: "neandertales-dw" });
    // What it is about, before it is seen.
    expect(screen.getByRole("dialog")).toHaveTextContent(/Historia.*Va con el tema «.*Prehistoria/);
    await user.click(button("Abrir en el navegador"));
    expect(backend.callsTo("learn_open_documentary_page")[0]!.args).toEqual({ key: "neandertales-dw", page: "watch" });
    await user.click(button("Ya lo he visto"));
    expect(within(screen.getByRole("region", { name: "Preguntas" })).getAllByRole("listitem")).toHaveLength(3);
    expect(screen.getByText(/Verlo no cuenta como aprendido/)).toBeInTheDocument();
    await user.click(button(/^Estudiar «/));
    expect(onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "history", moduleKey: "hi-01-01", minutes: 12 });
  });

  it("says that it cannot be played and offers the browser", async () => {
    vi.spyOn(navigator, "onLine", "get").mockReturnValue(false);
    const { user } = await openFilm("neandertales-dw");
    await user.click(await screen.findByRole("button", { name: /^Ver «Los neandertales/ }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("Parece que no hay conexión a internet.");
    expect(within(alert).getByRole("button", { name: "Abrir en el navegador" })).toBeInTheDocument();
  });

  it("says that the player failed and offers the browser", async () => {
    const { user } = await openFilm("neandertales-dw", {
      learn_get_documentary_player: () => {
        throw { kind: "storage", field: null, message: "No se ha podido preparar el vídeo." };
      },
    });
    await user.click(await screen.findByRole("button", { name: /^Ver «Los neandertales/ }));
    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent("No se ha podido preparar el vídeo.");
    expect(within(alert).getByRole("button", { name: "Abrir en el navegador" })).toBeInTheDocument();
  });

  it("of a domain that is not studied, says where it is added", async () => {
    const { user } = await openFilm("neandertales-dw", { learn_get_path: () => ({ ...SAMPLE.path, domains: SAMPLE.path.domains.filter((d) => d.domainId !== "history") }) });
    expect(await screen.findByText("Es de Historia, que ahora no estudias. Se añade en Ajustes, Aprender.")).toBeInTheDocument();
    await user.click(button("Ya lo he visto"));
    expect(screen.queryByRole("button", { name: /^Estudiar «/ })).not.toBeInTheDocument();
  });

  it("with the videos of the internet off it does not offer to watch it", async () => {
    await openFilm("neandertales-dw", { get_app_preferences: () => ({ online_videos: false }) });
    expect(await screen.findByText(/Los vídeos de internet están apagados/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Ver «/ })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Abrir en el navegador" })).not.toBeInTheDocument();
  });

  it("a film opens its page and shows its rating with the day it was read", async () => {
    const film = FILMS.find((f) => !f.watch && f.filmaffinity?.rating)!;
    const { user, backend } = await openFilm(film.key);
    expect(screen.getByText(/en FilmAffinity, con .* votos, el \d+ de \w+ de 2026\./)).toBeInTheDocument();
    await user.click(button("Ver su página en FilmAffinity"));
    expect(backend.callsTo("learn_open_documentary_page")[0]!.args).toEqual({ key: film.key, page: "info" });
  });
});
