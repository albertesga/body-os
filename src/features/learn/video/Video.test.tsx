import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { SaveCardInput } from "../../../ipc/bindings/learn/SaveCardInput";
import type { VideoStartInput } from "../../../ipc/bindings/learn/VideoStartInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { FollowUpLayer } from "./FollowUpLayer";
import { PendingVideos } from "./PendingVideos";
import { VideoClose } from "./VideoClose";
import { VideoLayer } from "./VideoLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const TITLE = "The history of English";

function open(handlers?: Handlers, prepare?: (tools: ReturnType<typeof learnBackend>["tools"]) => void) {
  const b = learnBackend(handlers);
  prepare?.(b.tools);
  const onClose = vi.fn();
  render(<VideoLayer sourceId={36} state={LEARN_READY} onClose={onClose} onOpenCard={vi.fn()} />);
  return { ...b, onClose };
}
/** Starts to watch with a choice of pauses and presses play. */
async function watch(pauses: string, handlers?: Handlers) {
  const b = open(handlers);
  await b.user.click(await screen.findByRole("button", { name: pauses }));
  await b.user.click(button("Empezar"));
  await b.user.click(await screen.findByRole("button", { name: `Ver «${TITLE}»` }));
  await screen.findByTitle(TITLE);
  const at = async (minute: string) => {
    const clock = screen.getByLabelText("Minuto del vídeo");
    await b.user.clear(clock);
    await b.user.type(clock, `${minute}{Enter}`);
  };
  return { ...b, at };
}

describe("Watching a video", () => {
  afterEach(() => vi.restoreAllMocks());

  it("asks how, and nothing is loaded until it is played", async () => {
    const { user, backend } = open();
    expect(await screen.findByRole("button", { name: "Con pausas cada 10 min", pressed: true })).toBeInTheDocument();
    await user.click(button("Con pausas cada 5 min"));
    await user.click(button("Empezar"));
    const input = backend.callsTo("learn_start_video")[0]!.args.input as VideoStartInput;
    expect(input).toEqual({ sourceId: 36, domainId: "english", objective: "", pauseIntervalMinutes: 5, activityKeys: ["pause_recall", "predict"] });
    expect(await screen.findByRole("button", { name: `Ver «${TITLE}»` })).toBeInTheDocument();
    expect(backend.callsTo("learn_get_video_address")).toHaveLength(0);
    expect(document.querySelector("iframe, video")).toBeNull();
  });

  it("stops when a pause is due, and the notes come only after answering", async () => {
    const { user, backend, at } = await watch("Con pausas cada 5 min");
    await at("1:10");
    await user.type(screen.getByLabelText("Nota en 1:10"), "Los anglos llegaron en el siglo V");
    await user.click(button("Guardar"));
    expect(await screen.findByText("Los anglos llegaron en el siglo V")).toBeInTheDocument();
    await at("5:00");
    const pause = await screen.findByRole("form", { name: "Pausa y recuerda" });
    expect(screen.queryByTitle(TITLE)).not.toBeInTheDocument();
    expect(screen.queryByText("Los anglos llegaron en el siglo V")).not.toBeInTheDocument();
    expect(pause).toHaveTextContent("De 0:00 a 5:00");
    await user.type(within(pause).getByRole("textbox"), "Que vinieron de Alemania");
    await user.click(within(pause).getByRole("button", { name: "Guardar y ver mis notas" }));
    const after = await screen.findByRole("region", { name: "Tu respuesta está guardada" });
    expect(after).toHaveTextContent("Los anglos llegaron en el siglo V");
    await user.click(within(after).getByRole("button", { name: "Una parte" }));
    await user.click(within(after).getByRole("button", { name: "Seguir viendo" }));
    expect(await screen.findByTitle(TITLE)).toBeInTheDocument();
    expect(backend.callsTo("learn_record_video_activity")[0]!.args.input).toMatchObject({ typeKey: "pause_recall", seconds: 300, windowStart: 0, fromPrompt: true });
    expect(backend.callsTo("learn_save_video_check")[0]!.args.check).toEqual({ criteria: [], recall: "partial" });
    // Saving what was recalled is not an answer about a card.
    expect(backend.callsTo("learn_record_review")).toHaveLength(0);
  });

  it("a pause can wait a minute", async () => {
    const { user, backend, at } = await watch("Con pausas cada 5 min");
    await at("5:00");
    await user.click(await screen.findByRole("button", { name: "Un minuto más" }));
    expect(await screen.findByTitle(TITLE)).toBeInTheDocument();
    expect(backend.callsTo("learn_resolve_video_pause")[0]!.args).toMatchObject({ position: 300, action: "snooze" });
    expect(screen.queryByRole("form", { name: "Pausa y recuerda" })).not.toBeInTheDocument();
  });

  it("without pauses it never stops, and notes work the same", async () => {
    const { user, backend, at } = await watch("Seguido");
    await at("9:30");
    expect(screen.getByTitle(TITLE)).toBeInTheDocument();
    await user.click(button("Por comprobar"));
    await user.type(screen.getByLabelText("Por comprobar en 9:30"), "¿Fue en 1066?");
    await user.click(button("Guardar"));
    const note = await screen.findByText("¿Fue en 1066?");
    expect(note.closest("li")).toHaveTextContent("Por comprobar, 9:30");
    expect(backend.callsTo("learn_get_video_pause")).toHaveLength(0);
    expect((backend.callsTo("learn_start_video")[0]!.args.input as VideoStartInput).pauseIntervalMinutes).toBeNull();
  });

  it("only counts the time it runs, and stopping takes the player away", async () => {
    const { user, backend, at } = await watch("Seguido");
    await at("2:00");
    await user.click(button("Parar"));
    expect(screen.queryByTitle(TITLE)).not.toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Seguir desde 2:00" })).toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo("learn_record_video_event").at(-1)!.args).toMatchObject({ kind: "pause", position: 120 }));
  });

  it("one left halfway goes on where it was, with its notes", async () => {
    const { user, backend } = open({}, (t) => (t.video = { ...structuredClone(TOOLS.video), positionSeconds: 245, endedAt: null }));
    expect(await screen.findByRole("heading", { name: "Lo dejaste a medias" })).toBeInTheDocument();
    await user.click(button("Seguir por 4:05"));
    expect(await screen.findByText("Los anglos llegaron en el siglo V")).toBeInTheDocument();
    expect(button("Seguir desde 4:05")).toBeInTheDocument();
    expect(backend.callsTo("learn_start_video")).toHaveLength(0);
  });

  it("from a mark it says where it goes, also with one left halfway", async () => {
    const b = learnBackend();
    b.tools.video = { ...structuredClone(TOOLS.video), positionSeconds: 245, endedAt: null };
    render(<VideoLayer sourceId={36} at={150} state={LEARN_READY} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    expect(await screen.findByText(/^Ibas por 4:05/)).toBeInTheDocument();
    await b.user.click(button("Seguir por 2:30"));
    expect(await screen.findByRole("button", { name: "Seguir desde 2:30" })).toBeInTheDocument();
  });

  it("going twice to the same mark goes there twice", async () => {
    const { user } = await watch("Seguido");
    await user.click(screen.getByText("Marcas"));
    const mark = button(/^2:30 Los normandos/);
    await user.click(mark);
    await waitFor(() => expect(screen.getByLabelText("Minuto del vídeo")).toHaveValue("2:30"));
    const first = screen.getByTitle(TITLE);
    await user.click(mark);
    await waitFor(() => expect(screen.getByTitle(TITLE)).not.toBe(first));
  });

  it("with the videos of the internet off it does not load the player", async () => {
    const { user, backend } = open({ get_app_preferences: () => ({ online_videos: false }) });
    await user.click(await screen.findByRole("button", { name: "Seguido" }));
    await user.click(button("Empezar"));
    expect(await screen.findByText(/Los vídeos de internet están apagados/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: `Ver «${TITLE}»` })).not.toBeInTheDocument();
    expect(backend.callsTo("learn_get_video_address")).toHaveLength(0);
  });

  it("a file of the computer plays here, also without connection, and jumps to a mark", async () => {
    const play = vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const own = structuredClone(TOOLS.sheets[1]!);
    own.player!.youtubeId = null;
    Object.assign(own.player!.video, { location: "local", fileName: "charla.mp4", fileExists: true });
    const { user, backend } = open({ get_app_preferences: () => ({ online_videos: false }), learn_get_source: () => own, learn_get_video_address: () => ({ from: "file", url: "bodyos-media://localhost/own/36?k=x" }) });
    await user.click(await screen.findByRole("button", { name: "Seguido" }));
    await user.click(button("Empezar"));
    await user.click(await screen.findByRole("button", { name: `Ver «${TITLE}»` }));
    const film = (await screen.findByLabelText(TITLE, { selector: "video" })) as HTMLVideoElement;
    expect(film).toHaveAttribute("src", "bodyos-media://localhost/own/36?k=x");
    expect(backend.callsTo("learn_get_video_address")[0]!.args).toEqual({ sourceId: 36, startSeconds: 0 });
    fireEvent.loadedMetadata(film);
    await user.click(screen.getByText("Marcas"));
    await user.click(button(/^2:30 Los normandos/));
    await waitFor(() => expect(film.currentTime).toBe(150));
    expect(play).toHaveBeenCalled();
  });

  it("ends with what the user takes from it", async () => {
    const { user, backend } = await watch("Seguido");
    await user.click(button("Terminar"));
    await user.type(await screen.findByLabelText("Con tus palabras"), "Es una mezcla");
    await user.click(button("Terminar el vídeo"));
    expect(await screen.findByRole("heading", { name: "¿Qué te llevas?" })).toBeInTheDocument();
    expect(backend.callsTo("learn_finish_video")[0]!.args).toMatchObject({ reflection: "Es una mezcla" });
    expect(screen.getByText(/Verlo no cuenta como aprendido/)).toBeInTheDocument();
  });
});

describe("After a video", () => {
  const close = async () => {
    const b = learnBackend();
    const on = { onDone: vi.fn(), onOpenCard: vi.fn() };
    render(<VideoClose sessionId={1} state={LEARN_READY} {...on} />);
    await screen.findByRole("heading", { name: "¿Qué te llevas?" });
    return { ...b, ...on };
  };

  it("keeps the ideas with the source, each once", async () => {
    const { user, backend } = await close();
    const ideas = screen.getByRole("region", { name: "Ideas principales" });
    await user.type(within(ideas).getByRole("textbox"), "El inglés viene de varias lenguas{Enter}El francés lo cambió{Enter}El orden importa");
    await user.click(within(ideas).getByRole("button", { name: "Guardar las ideas" }));
    expect(await within(ideas).findByText("El francés lo cambió")).toBeInTheDocument();
    expect(within(ideas).getAllByText("El inglés viene de varias lenguas")).toHaveLength(1);
    expect(backend.callsTo("learn_confirm_video_ideas")[0]!.args.ideas).toHaveLength(3);
  });

  it("turns notes into cards one by one, only when reviewed", async () => {
    const { user, backend, onOpenCard } = await close();
    const cards = screen.getByRole("region", { name: "Tarjetas" });
    await user.click(within(cards).getByRole("button", { name: "Proponer tarjetas" }));
    const review = await within(cards).findByRole("button", { name: "Revisar «Los anglos llegaron en el siglo V»" });
    expect(backend.callsTo("learn_save_card")).toHaveLength(0);
    // What is left to check is not known yet.
    expect(within(cards).queryByRole("button", { name: "Revisar «¿Fue en 1066?»" })).not.toBeInTheDocument();
    await user.click(review);
    const form = await screen.findByRole("dialog", { name: "Nueva tarjeta" });
    await user.click(await within(form).findByRole("button", { name: "Guardar" }));
    await user.click(await within(cards).findByRole("button", { name: /^Los anglos llegaron en el siglo V/ }));
    expect(onOpenCard).toHaveBeenCalledWith(expect.any(Number));
    const { origin } = backend.callsTo("learn_save_card")[0]!.args.input as SaveCardInput;
    expect(origin?.from).toBe("proposal");
  });

  it("marks as checked what was left to check, and says when it comes back", async () => {
    const { user, backend } = await close();
    await user.click(button("Ya he comprobado «¿Fue en 1066?»"));
    expect(await screen.findByText("✓ Comprobado")).toBeInTheDocument();
    await user.click(button("En 3 días"));
    expect(await screen.findByText(/^Practicar te lo recordará /)).toBeInTheDocument();
    expect(backend.callsTo("learn_schedule_video_follow_up")[0]!.args.input).toEqual({ sessionId: 1, inDays: 3, date: null });
  });

  it("days later Practicar asks for it, and answering scores no card", async () => {
    const { user, backend } = learnBackend({ learn_get_videos_pending: () => ({ open: null, followUps: [TOOLS.followUp.followUp], toVerify: [{ note: TOOLS.video.notes[1], sourceTitle: TITLE }] }) });
    const onRecall = vi.fn();
    const view = render(<PendingVideos refresh={0} onRecall={onRecall} onWatch={vi.fn()} />);
    expect(await screen.findByText("1 cosa por comprobar")).toBeInTheDocument();
    await user.click(button(`Recordar «${TITLE}»`));
    expect(onRecall).toHaveBeenCalledWith(TOOLS.followUp.followUp);
    view.unmount();
    render(<FollowUpLayer id={1} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    const answer = await screen.findByLabelText("¿Por qué no se perdió el inglés?");
    expect(screen.queryByText("Los anglos llegaron en el siglo V")).not.toBeInTheDocument();
    await user.type(answer, "Lo hablaba el pueblo");
    await user.click(button("Ver mis notas"));
    expect(await screen.findByText("Los anglos llegaron en el siglo V")).toBeInTheDocument();
    expect(backend.callsTo("learn_complete_video_follow_up")[0]!.args).toEqual({ id: 1, answers: [{ noteId: 3, answer: "Lo hablaba el pueblo" }] });
    expect(backend.callsTo("learn_record_review")).toHaveLength(0);
  });

  it("with nothing pending, Practicar shows nothing of videos", async () => {
    const { backend } = learnBackend();
    const { container } = render(<PendingVideos refresh={0} onRecall={vi.fn()} onWatch={vi.fn()} />);
    await waitFor(() => expect(backend.callsTo("learn_get_videos_pending")).toHaveLength(1));
    expect(container).toBeEmptyDOMElement();
  });
});
