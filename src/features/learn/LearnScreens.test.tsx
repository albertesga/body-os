import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { LEARN_NEEDS_SETUP, LEARN_READY, mockLearnState, SAMPLE, type LearnOptions } from "../../test/learnFixtures";
import { LearnGate } from "./LearnGate";
import { whenLabel } from "./labels";
import { PathScreen } from "./PathScreen";
import { PracticeScreen } from "./PracticeScreen";
import { LearnProgressScreen } from "./ProgressScreen";
import { TopicLayer } from "./TopicLayer";

type Handlers = Parameters<typeof mockBackend>[1];
function backendOf(o: LearnOptions = {}, handlers: Handlers = {}) {
  const learn = mockLearnState(o);
  return { learn, backend: mockBackend({ profile: PROFILE }, { ...learn.handlers, ...handlers }), user: userEvent.setup() };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });

describe("Setup", () => {
  const open = async (o: LearnOptions, handlers?: Handlers) => {
    const b = backendOf(o, handlers);
    const onStudy = vi.fn();
    render(
      <LearnGate title="Camino" onStudy={onStudy}>
        {() => <p>El camino</p>}
      </LearnGate>,
    );
    return { ...b, onStudy };
  };

  it("asks four things, saves them in order and offers the first session", async () => {
    const { user, backend, onStudy } = await open({ state: LEARN_NEEDS_SETUP });
    await user.click(await screen.findByRole("button", { name: "Historia" }));
    expect(screen.queryByText("¿Cuál es tu nivel de inglés?")).not.toBeInTheDocument();
    await user.click(button("Inglés"));
    expect(button("Inglés, preferencia 2")).toHaveAttribute("aria-pressed", "true");
    await user.click(button("B1"));
    await user.click(button("20 min"));
    await user.click(button("Viernes"));
    await user.click(button("Empezar"));
    expect(await screen.findByRole("heading", { name: "Empieza con Inglés" })).toBeInTheDocument();
    expect(backend.callsTo("learn_complete_setup")[0]!.args.input).toEqual({ domains: ["history", "english"], englishLevel: "B1", dailyMinutes: 20, studyDays: [0, 1, 2, 3], sessionMax: 45, timeSlot: null });
    await user.click(button("5 min"));
    await user.click(button("Empezar sesión"));
    expect(onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "english", minutes: 5 });
    await user.click(button("Ahora no"));
    expect(screen.getByText("El camino")).toBeInTheDocument();
  });

  it("does not go on without a domain or a level, and says what is missing", async () => {
    const { user, backend } = await open({ state: LEARN_NEEDS_SETUP });
    await user.click(await screen.findByRole("button", { name: "Empezar" }));
    expect(screen.getByText("Elige al menos un tema.")).toBeInTheDocument();
    await user.click(button("Inglés"));
    await user.click(button("Empezar"));
    expect(screen.getByText("Elige tu nivel aproximado.")).toBeInTheDocument();
    expect(backend.callsTo("learn_complete_setup")).toHaveLength(0);
  });

  it("offers the data of Learn OS first and brings it", async () => {
    const { user, backend } = await open({ state: { ...LEARN_NEEDS_SETUP, adoptable: true } });
    await user.click(await screen.findByRole("button", { name: "Traer mis datos de Learn OS" }));
    expect(await screen.findByText("El camino")).toBeInTheDocument();
    expect(backend.callsTo("learn_adopt_data")).toHaveLength(1);
  });

  it("explains why the data could not be brought and still lets the user start", async () => {
    const { user } = await open(
      { state: { ...LEARN_NEEDS_SETUP, adoptable: true } },
      {
        learn_adopt_data: () => {
          throw { kind: "validation", field: null, message: "Los datos son de una versión más nueva: actualiza Plan OS." };
        },
      },
    );
    await user.click(await screen.findByRole("button", { name: "Traer mis datos de Learn OS" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("actualiza Plan OS");
    expect(button("Empezar")).toBeEnabled();
  });

  it("says why Aprender cannot be opened", async () => {
    await open({ state: { ...LEARN_NEEDS_SETUP, status: "unavailable", message: "No se han podido abrir los datos de Aprender." } });
    expect(await screen.findByText("No se han podido abrir los datos de Aprender.")).toBeInTheDocument();
    expect(screen.queryByText("El camino")).not.toBeInTheDocument();
  });
});

describe("Path", () => {
  const open = async (o: LearnOptions = {}) => {
    const b = backendOf(o);
    const on = { onStudy: vi.fn(), onOpenTopic: vi.fn(), onOpenLibrary: vi.fn() };
    render(<PathScreen state={{ ...LEARN_READY, ...o.state }} refresh={0} {...on} />);
    await screen.findByRole("heading", { level: 1, name: "Camino" });
    return { ...b, ...on };
  };

  it("shows the topics of each domain in blocks and highlights the next one", async () => {
    const { user, onStudy, onOpenTopic } = await open();
    const next = screen.getByRole("region", { name: "Siguiente tema" });
    expect(next).toHaveTextContent("Sigue por aquí, nivel A1");
    await user.click(within(next).getByRole("button", { name: "Estudiar" }));
    expect(onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "english", moduleKey: "en-01-survival", minutes: 12 });
    await user.click(within(next).getByRole("button", { name: "20 min" }));
    await user.click(within(next).getByRole("button", { name: "Estudiar" }));
    expect(onStudy).toHaveBeenLastCalledWith(expect.objectContaining({ minutes: 20 }));
    expect(screen.getByRole("heading", { level: 2, name: /Primeros pasos/ })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: /^Supervivencia.*/ })).toHaveAttribute("aria-current", "step");
    await user.click(button(/^Hacer preguntas/));
    expect(onOpenTopic).toHaveBeenCalledWith("english", "en-14-questions");
    await user.click(button(/^Historia/));
    expect(screen.getAllByRole("button", { name: /^✓ / }).length).toBeGreaterThan(0);
  });

  it("adds the topics that are missing and says how many cards", async () => {
    const { user, learn } = await open();
    const pending = learn.state.path.domains.flatMap((d) => d.modules).filter((m) => !m.imported);
    const cards = pending.reduce((n, m) => n + m.cardCount, 0);
    await user.click(button("Añadir todos los temas"));
    expect(await screen.findByRole("status")).toHaveTextContent(`Hemos añadido ${cards.toLocaleString("es-ES")} tarjetas. Ninguna cuenta como aprendida`);
    await waitFor(() => expect(screen.queryByRole("button", { name: "Añadir todos los temas" })).not.toBeInTheDocument());
  });

  it("a domain of the user has no path: it leads to the library", async () => {
    const b = mockLearnState();
    b.state.path.domains = [{ domainId: "fotografia", name: "Fotografía", modules: [], next: null, completed: false }];
    mockBackend({}, b.handlers);
    const onOpenLibrary = vi.fn();
    render(<PathScreen state={LEARN_READY} refresh={0} onStudy={vi.fn()} onOpenTopic={vi.fn()} onOpenLibrary={onOpenLibrary} />);
    await userEvent.click(await screen.findByRole("button", { name: "Ir a la Biblioteca" }));
    expect(onOpenLibrary).toHaveBeenCalled();
  });

  it("a topic shows its cards, its films and one button to study it", async () => {
    const { user } = backendOf();
    const on = { onStudy: vi.fn(), onOpenCard: vi.fn(), onOpenFilm: vi.fn(), onClose: vi.fn() };
    render(<TopicLayer domainId="history" moduleKey="hi-01-01" minutes={12} {...on} />);
    const dialog = await screen.findByRole("dialog", { name: /Prehistoria/ });
    expect(dialog).toHaveTextContent(/Historia.*Recuerdas \d+ de \d+\./);
    const t = SAMPLE.topics.find((x) => x.key === "hi-01-01")!;
    await user.click(within(dialog).getByRole("button", { name: new RegExp(`^${t.cards[0]!.title}`) }));
    expect(on.onOpenCard).toHaveBeenCalledWith(t.cards[0]!.itemId);
    await user.click(within(dialog).getByRole("button", { name: /Los neandertales/ }));
    expect(on.onOpenFilm).toHaveBeenCalledWith("neandertales-dw");
    await user.click(within(dialog).getByRole("button", { name: "5 min" }));
    await user.click(within(dialog).getByRole("button", { name: "Estudiar este tema" }));
    expect(on.onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "history", moduleKey: "hi-01-01", minutes: 5 });
  });
});

describe("Practice", () => {
  const open = async (handlers?: Handlers) => {
    const b = backendOf({}, handlers);
    const on = { onStudy: vi.fn(), onOpenTopic: vi.fn(), onOpen: vi.fn() };
    render(<PracticeScreen state={LEARN_READY} refresh={0} {...on} />);
    await screen.findByRole("button", { name: /¿En qué siglo\?/ });
    return { ...b, ...on };
  };

  it("starts a round with one press, and filters by domain", async () => {
    const { user, onStudy } = await open();
    await user.click(button(/¿En qué siglo\?/));
    expect(onStudy).toHaveBeenCalledWith({ kind: "round", domainId: "history", format: "century" });
    await user.click(button("Humor"));
    expect(screen.queryByRole("button", { name: /¿En qué siglo\?/ })).not.toBeInTheDocument();
  });

  it("without an English voice it hides the listening ones and explains how to add it", async () => {
    await open();
    expect(screen.queryByRole("button", { name: /Dictado/ })).not.toBeInTheDocument();
    expect(screen.getByText(/necesitan una voz inglesa instalada/)).toBeInTheDocument();
  });

  it("says how many cards are missing and leads to the topic that has them", async () => {
    const { user, onOpenTopic } = await open({
      learn_list_formats: () => SAMPLE.formats.map((f) => (f.key === "before" ? { ...f, available: false, missing: "Necesita 2 tarjetas con fecha y tienes 1" } : f)),
    });
    const card = screen.getByText("Necesita 2 tarjetas con fecha y tienes 1.").closest("li")!;
    await user.click(within(card).getByRole("button", { name: /^Ver «/ }));
    expect(onOpenTopic).toHaveBeenCalledWith("history", "hi-01-03");
  });

  it("starts the reviews of today or leaves them for tomorrow without calling them late", async () => {
    let left = SAMPLE.queue.items;
    const { user, backend, onStudy } = await open({
      learn_get_review_queue: () => ({ ...SAMPLE.queue, items: left, dueTotal: left.length }),
      learn_postpone_reviews: () => ((left = []), { postponed: 7, until: "2026-12-11" }),
    });
    const due = await screen.findByRole("region", { name: "Repasos de hoy" });
    expect(due).toHaveTextContent(`${SAMPLE.queue.items.length}repasos para hoy`);
    await user.click(within(due).getByRole("button", { name: "Repasar" }));
    expect(onStudy).toHaveBeenCalledWith({ kind: "review" });
    await user.click(within(due).getByRole("button", { name: "Dejarlo para mañana" }));
    expect(await within(due).findByText("No cuentan como retraso.")).toBeInTheDocument();
    expect(backend.callsTo("learn_postpone_reviews")[0]!.args.input).toMatchObject({ scope: "today", days: 1 });
  });
});

describe("Progress", () => {
  it("tells the time, what is recalled and what is used apart, by domain", async () => {
    backendOf();
    render(<LearnProgressScreen refresh={0} onOpen={vi.fn()} />);
    const english = await screen.findByRole("region", { name: "Inglés" });
    expect(english).toHaveTextContent("1 h 36 min de estudio");
    expect(english).toHaveTextContent("18 de 27sin mirar");
    expect(english).toHaveTextContent("3 vecesusado");
    expect(english).toHaveTextContent("6 de 40tarjetas recordadas");
    expect(document.body).not.toHaveTextContent("%");
  });

  it("draws no conclusion from a few answers", async () => {
    backendOf({}, { learn_get_progress: () => ({ ...SAMPLE.progress, domains: [{ ...SAMPLE.progress.domains[3]!, asked: 3, recalled: 3, enough: false }] }) });
    render(<LearnProgressScreen refresh={0} onOpen={vi.fn()} />);
    expect(await screen.findByRole("region", { name: "Humor" })).toHaveTextContent("Aún son pocasCon 3 respuestas todavía no se puede saber cómo vas.");
  });

  it("names the days to a review by the calendar, not by hours", () => {
    const now = new Date(2026, 11, 10, 23, 30);
    expect(whenLabel(new Date(2026, 11, 11, 0, 30).toISOString(), now)).toBe("mañana");
    expect(whenLabel(new Date(2026, 11, 1).toISOString(), now)).toBe("hoy");
    expect(whenLabel(new Date(2026, 11, 14, 9).toISOString(), now)).toBe("en 4 días");
    expect(whenLabel(new Date(2027, 2, 10).toISOString(), now)).toBe("en 3 meses");
  });
});
