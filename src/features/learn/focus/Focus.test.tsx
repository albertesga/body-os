import { act, render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { FocusCompleteInput } from "../../../ipc/bindings/learn/FocusCompleteInput";
import type { FocusStartInput } from "../../../ipc/bindings/learn/FocusStartInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { FocusLayer } from "./FocusLayer";
import type { FocusStart } from "./FocusSetupForm";
import { PendingPractice } from "./PendingPractice";
import { PastSessionLayer, SessionsLayer } from "./SessionsLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
type Tools = ReturnType<typeof learnBackend>["tools"];

async function open(o: { handlers?: Handlers; start?: FocusStart; prepare?: (t: Tools) => void } = {}) {
  const b = learnBackend(o.handlers);
  o.prepare?.(b.tools);
  const on = { onClose: vi.fn(), onOpenCard: vi.fn() };
  const view = render(<FocusLayer state={LEARN_READY} start={o.start} {...on} />);
  await waitFor(() => expect(screen.queryByText("Cargando…")).not.toBeInTheDocument());
  return { ...b, ...on, view };
}
const starts = (b: ReturnType<typeof learnBackend>["backend"]) => b.callsTo("learn_start_focus").map((c) => c.args.input as FocusStartInput);
/** Starts with the proposal, which begins by recalling. */
async function run(o: Parameters<typeof open>[0] = {}) {
  const b = await open(o);
  await waitFor(() => expect(button("Empezar")).toBeEnabled());
  await b.user.click(button("Empezar"));
  await screen.findByRole("list", { name: "Partes de la sesión" });
  return b;
}

describe("Preparing a session", () => {
  it("starts as it is proposed, with nothing else to touch", async () => {
    const { user, backend } = await open();
    await user.click(button("Inglés"));
    await waitFor(() => expect(button("Empezar")).toBeEnabled());
    expect(within(screen.getByRole("list", { name: "Reparto del tiempo" })).getAllByRole("listitem")).toHaveLength(4);
    await user.click(button("Empezar"));
    await screen.findByRole("list", { name: "Partes de la sesión" });
    expect(starts(backend)[0]).toMatchObject({ domainId: "english", origin: "domain", topicId: null, itemId: null, plannedMinutes: 25 });
    expect(starts(backend)[0]!.stages.map((s) => s.stage)).toEqual(["warm_up", "retrieval", "application", "reflection"]);
  });

  it("with only recalling left, the session has that part", async () => {
    const { user, backend } = await open();
    await user.click(screen.getByText("Elegir las partes, el tema y el tiempo"));
    for (const box of screen.getAllByRole("checkbox", { checked: true })) if (box !== screen.getByRole("checkbox", { name: "Recordar" })) await user.click(box);
    await waitFor(() => expect(within(screen.getByRole("list", { name: "Reparto del tiempo" })).getAllByRole("listitem")).toHaveLength(1));
    await user.click(button("Empezar"));
    await waitFor(() => expect(starts(backend)).toHaveLength(1));
    expect(starts(backend)[0]!.stages.map((s) => s.stage)).toEqual(["retrieval"]);
  });

  it("without any part it says so and does not start", async () => {
    const { user, backend } = await open();
    await user.click(screen.getByText("Elegir las partes, el tema y el tiempo"));
    for (const box of screen.getAllByRole("checkbox", { checked: true })) await user.click(box);
    expect(await screen.findByRole("alert")).toHaveTextContent("Elige al menos una parte");
    expect(button("Empezar")).toBeDisabled();
    expect(starts(backend)).toHaveLength(0);
  });

  it("is about one card when it is asked from its sheet", async () => {
    const { user, backend } = await open({ start: { domainId: "history", card: { id: 47, title: "Código de Hammurabi" } } });
    await waitFor(() => expect(button("Empezar")).toBeEnabled());
    expect(screen.getByLabelText("Sobre qué")).toHaveDisplayValue("La tarjeta «Código de Hammurabi»");
    await user.click(button("Empezar"));
    await waitFor(() => expect(starts(backend)[0]).toMatchObject({ domainId: "history", origin: "card", itemId: 47 }));
  });
});

describe("During a session", () => {
  const here = () => within(screen.getByRole("list", { name: "Partes de la sesión" })).getAllByRole("listitem").find((li) => li.getAttribute("aria-current") === "step")!;

  it("goes from one part to the next, or skips it", async () => {
    const { user, tools } = await run();
    const first = here().textContent;
    await user.click(button(/^Pasar a /));
    await waitFor(() => expect(here().textContent).not.toBe(first));
    await user.click(button("Saltar esta parte"));
    await waitFor(() => expect(tools.focus!.stages.map((s) => s.state)).toEqual(["done", "skipped", "current", "pending"]));
  });

  it("the time in pause does not count, and what is half written stays", async () => {
    vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"], now: new Date(2026, 11, 10, 13, 20) });
    try {
      const { user } = await run();
      await user.type(await screen.findByLabelText("Tu respuesta (opcional)"), "encantado");
      act(() => void vi.advanceTimersByTime(60_000));
      expect(screen.getByRole("timer")).toHaveTextContent("1:00 de 25:00");
      await user.click(button("Parar un momento"));
      expect(await screen.findByText("Este rato no cuenta.")).toBeInTheDocument();
      const stopped = screen.getByRole("timer").textContent;
      act(() => void vi.advanceTimersByTime(300_000));
      expect(screen.getByRole("timer")).toHaveTextContent(stopped!);
      await user.click(button("Seguir"));
      expect(await screen.findByLabelText("Tu respuesta (opcional)")).toHaveValue("encantado");
    } finally {
      vi.useRealTimers();
    }
  });

  it("asks before leaving something written that is not saved", async () => {
    const { user, onClose, backend } = await run();
    await user.type(await screen.findByLabelText("Tu respuesta (opcional)"), "encantado");
    await user.click(button("Parar y salir"));
    const ask = await screen.findByRole("alertdialog", { name: "Salir sin guardar" });
    expect(onClose).not.toHaveBeenCalled();
    await user.click(within(ask).getByRole("button", { name: "Salir sin guardar" }));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(backend.callsTo("learn_record_focus_event").at(-1)!.args.input).toMatchObject({ kind: "pause" });
  });

  it("left halfway, Practicar offers to go on with it", async () => {
    const { tools, user } = learnBackend();
    tools.focus = { ...structuredClone(TOOLS.focus), status: "paused", running: false, activeSeconds: 420 };
    const onOpen = vi.fn();
    render(<PendingPractice refresh={0} onOpen={onOpen} />);
    const pending = await screen.findByRole("region", { name: "Pendiente" });
    expect(pending).toHaveTextContent("Tienes una sesión a medias Historia, 7 de 15 min");
    await user.click(within(pending).getByRole("button", { name: "Seguirla" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "focus" });
    await user.click(within(pending).getByRole("button", { name: "Terminarla" }));
    expect(onOpen).toHaveBeenLastCalledWith({ kind: "focus", ending: true });
  });

  it("left halfway it can be ended without going on, with what was done", async () => {
    const { tools, user, backend } = learnBackend();
    tools.focus = { ...structuredClone(TOOLS.focus), status: "paused", running: false, activeSeconds: 420 };
    render(<FocusLayer state={LEARN_READY} ending onClose={vi.fn()} onOpenCard={vi.fn()} />);
    expect(await screen.findByRole("heading", { name: "Antes de terminar" })).toBeInTheDocument();
    await user.click(button("Terminar la sesión"));
    expect(await screen.findByRole("heading", { name: "Sesión guardada" })).toBeInTheDocument();
    expect(backend.callsTo("learn_record_focus_event")).toHaveLength(0);
  });

  it("opens where it was left, in pause", async () => {
    await open({ prepare: (t) => (t.focus = { ...structuredClone(TOOLS.focus), status: "paused", running: false, activeSeconds: 420 }) });
    expect(await screen.findByRole("heading", { name: /^Ibas por / })).toBeInTheDocument();
    expect(screen.getByRole("timer")).toHaveTextContent("7:00 de 15:00");
  });

  it("ends early with what was done, and the rest as not done", async () => {
    const { user, backend, onClose } = await run();
    await user.click(button(/^Pasar a /));
    await user.click(await screen.findByRole("button", { name: "Terminar ya" }));
    expect(await screen.findByText("3 partes quedarán sin hacer, y no pasa nada.")).toBeInTheDocument();
    await user.type(screen.getByLabelText("Lo que te ha costado"), "Los verbos");
    await user.click(button("4"));
    await user.click(button("Terminar la sesión"));
    expect(await screen.findByRole("heading", { name: "Sesión guardada" })).toBeInTheDocument();
    expect(backend.callsTo("learn_finish_focus")[0]!.args.input as FocusCompleteInput).toMatchObject({ difficulties: "Los verbos", reflection: "", confidence: 4 });
    const parts = within(screen.getByRole("region", { name: "Partes" })).getAllByRole("listitem").map((li) => li.querySelector("em")!.textContent);
    expect(parts).toEqual(["Hecha", "A medias", "Sin hacer", "Sin hacer"]);
    // Time is not learning: without answers it does not say that anything was recalled.
    expect(screen.getByText("En esta sesión no hubo preguntas ni ejercicios.")).toBeInTheDocument();
    await user.click(button("Listo"));
    expect(onClose).toHaveBeenCalled();
  });

  it("shows the new material without counting it as recalled", async () => {
    const { user, backend, onOpenCard } = await open({
      prepare: (t) => {
        const s = structuredClone(TOOLS.focus);
        s.stages = [{ ...s.stages[0]!, stage: "input", label: "Input", methodKey: null, methodLabel: null, state: "current" }];
        t.focus = s;
      },
    });
    expect(await screen.findByText("Mirar una tarjeta no cuenta como recordarla: eso viene después.")).toBeInTheDocument();
    const first = TOOLS.focusCards.newItems[0]!;
    await user.click(await screen.findByRole("button", { name: `Ver ${first.title}` }));
    expect(onOpenCard).toHaveBeenCalledWith(first.id);
    await user.click(button(`${first.title}: ya la he mirado`));
    await waitFor(() => expect(backend.callsTo("learn_mark_focus_card")[0]!.args.input).toMatchObject({ itemId: first.id, role: "studied" }));
    expect(backend.callsTo("learn_record_review")).toHaveLength(0);
  });
});

describe("Past sessions", () => {
  it("lists them and opens one", async () => {
    const { user } = learnBackend();
    const onOpen = vi.fn();
    render(<SessionsLayer onClose={vi.fn()} onOpen={onOpen} />);
    const [first] = await screen.findAllByRole("button", { name: /minutos?$/ });
    expect(screen.getAllByRole("listitem")).toHaveLength(TOOLS.sessions.filter((s) => s.status === "completed").length);
    await user.click(first!);
    expect(onOpen).toHaveBeenCalledWith(TOOLS.sessions[0]!.id);
  });

  it("tells time, answers and new cards apart", async () => {
    const s = structuredClone(TOOLS.focus);
    Object.assign(s, { status: "completed", activeSeconds: 900, newConcepts: [{ id: 47, title: "Código de Hammurabi", typeLabel: "Documento" }], concepts: [] });
    Object.assign(s.results, { reviewsCompleted: 5, reviewsSuccess: 3, tasksCompleted: 1 });
    learnBackend({ learn_get_focus: () => s });
    render(<PastSessionLayer id={1} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    expect(await screen.findByText("15 minutos")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Lo que has demostrado" })).toHaveTextContent("3 de 5 respuestas acertadas y 1 ejercicio escrito o hablado.");
    expect(within(screen.getByRole("region", { name: "Tarjetas nuevas" })).getByRole("button", { name: "Código de Hammurabi" })).toBeInTheDocument();
  });
});
