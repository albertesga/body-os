import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Step } from "../../../ipc/bindings/learn/Step";
import { mockBackend, PROFILE } from "../../../test/fixtures";
import { mockLearnState, SAMPLE } from "../../../test/learnFixtures";
import { SessionLayer, type StudyTarget } from "./SessionLayer";
import { reviewStep, withRepeat } from "./steps";

const stepsOf = (format: string, domainId = "english") => SAMPLE.rounds.find((r) => r.format === format && r.domainId === domainId)!.steps;
const cardStep = (domainId = "english") => SAMPLE.lessons.find((l) => l.domainId === domainId)!.steps[0]!;

/** A session of the engine with only these steps, or a round with them. */
async function setup(steps: Step[], o: { target?: StudyTarget; handlers?: Parameters<typeof mockBackend>[1]; note?: string } = {}) {
  const learn = mockLearnState({ blocks: [{ id: 5, date: "2026-12-10", domain_id: "english" }] });
  const target = o.target ?? { kind: "session", domainId: "english", minutes: 12, blockId: 5 };
  const backend = mockBackend({ profile: PROFILE }, {
    ...learn.handlers,
    learn_start_session: (a) => ({ ...(learn.handlers.learn_start_session!(a) as object), steps, note: o.note ?? null }),
    learn_compose_round: () => ({ format: steps[0]?.format, domainId: "english", steps }),
    ...o.handlers,
  });
  const onExit = vi.fn();
  const user = userEvent.setup();
  render(<SessionLayer target={target} onExit={onExit} />);
  await waitFor(() => expect(screen.queryByText("Preparando la sesión…")).not.toBeInTheDocument());
  return { user, backend, learn, onExit };
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const next = (user: ReturnType<typeof userEvent.setup>) => user.click(button("Seguir"));
const option = (s: Step, right: boolean) => s.options.find((o) => s.correct.includes(o.id) === right)!.text;
/** An option is named with its number. */
const choose = (text: string) => screen.getAllByRole("button").find((b) => b.hasAttribute("data-option") && b.textContent!.includes(text))!;

/** A local English voice, which jsdom has not. */
function withVoice() {
  const speak = vi.fn();
  vi.stubGlobal("SpeechSynthesisUtterance", class { constructor(public text: string) {} });
  vi.stubGlobal("speechSynthesis", { getVoices: () => [{ lang: "en-GB", localService: true, default: true, voiceURI: "local" }], speak, cancel: vi.fn(), addEventListener: vi.fn(), removeEventListener: vi.fn() });
  return speak;
}
afterEach(() => vi.unstubAllGlobals());

describe("Session", () => {
  it("goes from a new card to the summary, saving each answer as it is given", async () => {
    const translate = stepsOf("translate")[0]!;
    const { user, backend, learn, onExit } = await setup([cardStep(), translate], { note: "Hoy sin tarjetas nuevas: con los repasos que tocan ya hay bastante." });
    // The focus arrives in an effect, which a busy machine runs after the heading is found.
    await waitFor(() => expect(screen.getByRole("heading", { level: 1, name: "Tarjeta nueva" })).toHaveFocus());
    expect(screen.getByText(/Hoy sin tarjetas nuevas/)).toBeInTheDocument();
    expect(screen.getByText("1 de 2")).toBeInTheDocument();
    expect(within(screen.getByRole("list", { name: "Partes de la sesión" })).getByText("Conoce").closest("li")).toHaveAttribute("aria-current", "step");
    await next(user);

    const field = screen.getByRole("textbox", { name: "Tu respuesta" });
    expect(field).toHaveFocus();
    expect(screen.queryByText(translate.answer)).not.toBeInTheDocument();
    await user.type(field, "encantado de conocerte{Enter}");
    expect(await screen.findByRole("status")).toHaveTextContent(/Correcto.*Encantado de conocerte/);
    expect(button("Seguir")).toHaveFocus();
    expect(backend.callsTo("learn_record_review")[0]!.args.input).toMatchObject({ promptId: 1, rating: 3, origin: "focus", focusSessionId: 1, answerText: "encantado de conocerte" });
    await user.keyboard("{Enter}");

    expect(await screen.findByRole("heading", { name: "Has recordado 1 de 1 sin mirar" })).toBeInTheDocument();
    expect(screen.getByText("2 tarjetas nuevas en marcha.")).toBeInTheDocument();
    expect(screen.getByText(/El próximo repaso es .*«Nice to meet you»/)).toBeInTheDocument();
    expect(backend.callsTo("learn_finish_session")[0]!.args.input).toMatchObject({ session_id: 1, block_id: 5, completed: true });
    expect(learn.state.blocks[0]!.status).toBe("done");
    await user.click(button("Terminar"));
    expect(onExit).toHaveBeenCalled();
  });

  it("shows what was missed and asks it once more, without a second review", async () => {
    const s = stepsOf("translate")[0]!;
    const { user, backend } = await setup([s]);
    await user.click(button("No lo sé"));
    expect(await screen.findByRole("status")).toHaveTextContent(/Esta era la respuesta.*Encantado de conocerte.*Volverá a salir antes de terminar/);
    await next(user);
    await user.type(screen.getByRole("textbox"), "Encantado de conocerte{Enter}");
    await screen.findByText(/Correcto/);
    await next(user);
    await screen.findByRole("heading", { name: "Has recordado 0 de 1 sin mirar" });
    expect(backend.callsTo("learn_record_review")).toHaveLength(1);
  });

  it("forgives a typo and lets the user say that it was not that", async () => {
    const s = stepsOf("translate")[0]!;
    const { user, backend } = await setup([s]);
    await user.type(screen.getByRole("textbox"), "encantado de conocerti{Enter}");
    expect(await screen.findByRole("status")).toHaveTextContent(/Correcto, con una errata.*Encantado de conocerte/);
    await user.click(button("No era eso"));
    expect(screen.getByRole("status")).toHaveTextContent("Anotada como fallo");
    await waitFor(() => expect(backend.callsTo("learn_correct_review")[0]!.args).toEqual({ reviewId: 1, rating: 1 }));
    await next(user);
    expect(screen.getByText("2 de 2")).toBeInTheDocument();
  });

  it("lets the user reject an answer that the check took for good", async () => {
    const { user, backend } = await setup([stepsOf("translate")[0]!]);
    await user.type(screen.getByRole("textbox"), "Encantado de conocerte{Enter}");
    await user.click(await screen.findByRole("button", { name: "No era eso" }));
    await waitFor(() => expect(backend.callsTo("learn_correct_review")[0]!.args).toEqual({ reviewId: 1, rating: 1 }));
    await next(user);
    // The repeat is only practice: there is nothing to correct.
    await user.type(screen.getByRole("textbox"), "Encantado de conocerte{Enter}");
    await screen.findByText(/Correcto/);
    expect(screen.queryByRole("button", { name: "No era eso" })).not.toBeInTheDocument();
  });

  it("takes as valid an answer that the card does not have", async () => {
    const s = stepsOf("translate")[0]!;
    const { user, backend } = await setup([s]);
    await user.type(screen.getByRole("textbox"), "un placer{Enter}");
    await screen.findByText("No era eso");
    await user.click(button("Mi respuesta era válida"));
    await waitFor(() => expect(backend.callsTo("learn_correct_review")[0]!.args).toEqual({ reviewId: 1, rating: 3 }));
    await next(user);
    expect(await screen.findByRole("heading", { name: "Has recordado 1 de 1 sin mirar" })).toBeInTheDocument();
  });

  it("tells when an answer could not be saved and tries again", async () => {
    const s = stepsOf("translate")[0]!;
    let fails = true;
    const { user, backend } = await setup([s], {
      handlers: {
        learn_record_review: () => {
          if (fails) throw { kind: "storage", field: null, message: "El disco está lleno." };
          return { reviewId: 9 };
        },
      },
    });
    await user.type(screen.getByRole("textbox"), "Encantado de conocerte{Enter}");
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha guardado una respuesta: El disco está lleno.");
    fails = false;
    await user.click(button("Reintentar"));
    await waitFor(() => expect(screen.queryByRole("alert")).not.toBeInTheDocument());
    expect(backend.callsTo("learn_record_review")).toHaveLength(2);
  });

  it("asks before leaving halfway and closes the session with what was answered", async () => {
    const { user, backend, learn, onExit } = await setup([cardStep(), stepsOf("translate")[0]!]);
    await user.keyboard("{Escape}");
    const ask = screen.getByRole("alertdialog", { name: "Salir de la sesión" });
    expect(within(ask).getByRole("button", { name: "Seguir aquí" })).toHaveFocus();
    await user.click(within(ask).getByRole("button", { name: "Seguir aquí" }));
    expect(screen.queryByRole("alertdialog")).not.toBeInTheDocument();
    await user.click(button("Salir de la sesión"));
    await user.click(button("Salir"));
    await waitFor(() => expect(onExit).toHaveBeenCalled());
    expect(backend.callsTo("learn_finish_session")[0]!.args.input).toMatchObject({ completed: false });
    expect(learn.state.blocks[0]!.status).toBe("pending");
  });

  it("explains why there is nothing to study instead of opening an empty session", async () => {
    const { user, onExit } = await setup([], {
      handlers: {
        learn_start_session: () => {
          throw { kind: "validation", field: null, message: "Aún no hay tarjetas en Inglés." };
        },
      },
    });
    expect(await screen.findByRole("alert")).toHaveTextContent("Aún no hay tarjetas en Inglés.");
    await user.click(button("Volver"));
    expect(onExit).toHaveBeenCalled();
  });

  it("starts another short one at the end", async () => {
    const { user, backend } = await setup([cardStep()]);
    await next(user);
    await user.click(await screen.findByRole("button", { name: "Otra sesión corta" }));
    await screen.findByRole("heading", { name: "Tarjeta nueva" });
    expect(backend.callsTo("learn_start_session")[1]!.args.input).toMatchObject({ domainId: "english", minutes: 5 });
  });
});

describe("Closed exercises", () => {
  it("chooses with a number and checks with Enter", async () => {
    const s = stepsOf("century", "history")[0]!;
    const { user } = await setup([s]);
    await user.keyboard("2");
    expect(choose(s.options[1]!.text)).toHaveAttribute("aria-pressed", "true");
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("status")).toHaveTextContent(s.correct.includes(s.options[1]!.id) ? "Correcto" : "No era eso");
    expect(button("Seguir")).toHaveFocus();
  });

  it.each([
    ["device", "rhetoric"],
    ["technique", "humor"],
    ["true_false", "history"],
    ["century", "history"],
  ])("%s: marks the right one, also after a mistake", async (format, domain) => {
    const s = stepsOf(format, domain)[0]!;
    const { user } = await setup([s], { target: { kind: "round", domainId: domain, format } });
    await user.click(choose(option(s, false)));
    expect(await screen.findByRole("status")).toHaveTextContent("No era eso");
    expect(choose(option(s, true))).toHaveAttribute("data-r", "right");
    expect(choose(option(s, false))).toHaveAttribute("data-r", "wrong");
    await next(user);
    await user.click(choose(option(s, true)));
    await screen.findByText(/Correcto/);
    await next(user);
    expect(await screen.findByRole("heading", { name: "0 de 1 a la primera" })).toBeInTheDocument();
  });

  it("who: gives the clues one by one", async () => {
    const s = stepsOf("who", "history")[0]!;
    const { user } = await setup([s]);
    expect(screen.queryByText(s.hints[1]!)).not.toBeInTheDocument();
    await user.click(button("Otra pista"));
    expect(screen.getByText(s.hints[1]!)).toBeInTheDocument();
  });

  it("before: two halves, also with the arrows", async () => {
    const s = stepsOf("before", "history")[0]!;
    const { user } = await setup([s]);
    await user.keyboard(s.correct[0] === s.options[1]!.id ? "{ArrowRight}" : "{ArrowLeft}");
    await user.keyboard("{Enter}");
    expect(await screen.findByRole("status")).toHaveTextContent("Correcto");
    expect(screen.getByText("✓ Fue antes")).toBeInTheDocument();
  });

  it("match: a wrong pair can be tried again but counts as missed", async () => {
    const s = structuredClone(stepsOf("match")[0]!);
    s.pairs.forEach((p, i) => (p.promptId = 100 + i));
    const { user, backend } = await setup([s]);
    const [a, b, ...rest] = s.pairs;
    await user.click(button(a!.left));
    await user.click(button(b!.right));
    expect(screen.getByRole("status")).toHaveTextContent("Esa pareja no es correcta");
    for (const p of [a!, b!, ...rest]) {
      await user.click(button(p.left));
      await user.click(button(p.right));
    }
    expect(await screen.findByText(`2 de ${s.pairs.length} a la primera`)).toBeInTheDocument();
    const ratings = Object.fromEntries(backend.callsTo("learn_record_review").map((c) => [(c.args.input as { promptId: number }).promptId, (c.args.input as { rating: number }).rating]));
    expect(ratings).toEqual({ 100: 1, 101: 1, 102: 3, 103: 3 });
  });

  it("order_words: builds the sentence word by word", async () => {
    const s = stepsOf("order_words")[0]!;
    const { user } = await setup([s]);
    const words = () => screen.getByRole("group", { name: "Palabras" });
    for (const id of s.correct) await user.click(within(words()).getByRole("button", { name: s.options.find((o) => o.id === id)!.text }));
    expect(screen.getByRole("group", { name: "Tu frase" })).toHaveTextContent(s.answer.replaceAll(" ", ""));
    await user.click(button("Comprobar"));
    expect(await screen.findByRole("status")).toHaveTextContent("Correcto");
  });

  it("timeline: moves the facts and shows the right order", async () => {
    const s = stepsOf("timeline", "history")[0]!;
    const { user } = await setup([s]);
    const order = () => screen.getAllByRole("listitem").map((li) => li.querySelector("span")?.textContent).filter(Boolean);
    const first = s.options.find((o) => o.id === s.correct[0])!.text;
    while (order()[0] !== first) await user.click(button(`Subir ${first}`));
    await user.click(button("Comprobar"));
    expect(await screen.findByRole("status")).toBeInTheDocument();
    expect(order()).toEqual(s.correct.map((id) => s.options.find((o) => o.id === id)!.text));
  });
});

describe("Open exercises", () => {
  it("recall: hides the answer until the attempt and the user judges it", async () => {
    const s = SAMPLE.lessons.find((l) => l.domainId === "history")!.steps.find((x) => x.format === "recall")!;
    const { user, backend } = await setup([s]);
    expect(screen.queryByRole("status")).not.toBeInTheDocument();
    await user.click(button("Ver la respuesta"));
    expect(screen.getByRole("status")).toHaveTextContent(s.answer);
    await user.click(button("A medias"));
    await screen.findByRole("heading", { name: /Has recordado/ });
    expect(backend.callsTo("learn_record_review")[0]!.args.input).toMatchObject({ rating: 2 });
  });

  it("recall: the last question also comes back before the end", async () => {
    const s = SAMPLE.lessons.find((l) => l.domainId === "history")!.steps.find((x) => x.format === "recall")!;
    const { user, backend } = await setup([s]);
    await user.click(button("Ver la respuesta"));
    await user.click(button("No me salió"));
    expect(screen.getByText("2 de 2")).toBeInTheDocument();
    expect(backend.callsTo("learn_finish_session")).toHaveLength(0);
    await user.click(button("Ver la respuesta"));
    await user.click(button("Me salió"));
    await screen.findByRole("heading", { name: "Has recordado 0 de 1 sin mirar" });
    expect(backend.callsTo("learn_finish_session")).toHaveLength(1);
    expect(backend.callsTo("learn_record_review")).toHaveLength(1);
  });

  it("say: is spoken from the translation, then compared", async () => {
    const s = stepsOf("say")[0]!;
    const { user } = await setup([s]);
    expect(screen.queryByText(s.answer)).not.toBeInTheDocument();
    await user.click(button("Ya la he dicho, ver la respuesta"));
    expect(screen.getByText(s.answer)).toBeInTheDocument();
    await user.keyboard("3");
    expect(await screen.findByRole("heading", { name: /Hoy todo ha sido práctica|Has recordado/ })).toBeInTheDocument();
  });

  it("speak: the model answer waits until the user has spoken", async () => {
    const s = stepsOf("speak")[0]!;
    const { user, backend } = await setup([s]);
    expect(screen.getByRole("heading", { name: "Tarea oral: prepárate" })).toBeInTheDocument();
    expect(screen.queryByText(s.answer)).not.toBeInTheDocument();
    await user.click(button("Pausar"));
    expect(button("Seguir")).toBeInTheDocument();
    await user.click(button("Empezar a hablar"));
    expect(screen.queryByText(s.answer)).not.toBeInTheDocument();
    await user.click(button("He terminado"));
    expect(screen.getByText(s.answer)).toBeInTheDocument();
    await next(user);
    await user.keyboard("1");
    await user.click(button("Guardar"));
    await waitFor(() => expect(backend.callsTo("learn_record_practice")).toHaveLength(1));
    const { attempt } = backend.callsTo("learn_record_practice")[0]!.args.input as { attempt: { methodKey: string; answer: { rubric: Record<string, boolean> } } };
    expect(attempt.answer.rubric[s.criteria[0]!.key]).toBe(true);
    expect(attempt.answer.rubric[s.criteria[1]!.key]).toBe(false);
  });

  it("minute: counts down and says when the time is over", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const s = stepsOf("minute", "rhetoric")[0]!;
      const { user } = await setup([s], { target: { kind: "round", domainId: "rhetoric", format: "minute" } });
      expect(screen.getByRole("timer")).toHaveTextContent("1:00");
      await user.click(button("Empezar a hablar"));
      act(() => void vi.advanceTimersByTime(61_000));
      expect(await screen.findByText(/Tiempo\. Apunta tu idea principal/)).toBeInTheDocument();
      await user.click(button("He terminado"));
      expect(screen.getByRole("heading", { name: "¿Qué cumple?" })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it("punchlines: three texts and their criteria", async () => {
    const s = stepsOf("punchlines", "humor")[0]!;
    const { user, backend } = await setup([s], { target: { kind: "round", domainId: "humor", format: "punchlines" } });
    expect(screen.getAllByRole("textbox")).toHaveLength(3);
    await user.type(screen.getByRole("textbox", { name: "Remate 1" }), "Y siempre llega a las tres y cinco.");
    await user.click(button("He terminado"));
    for (const c of s.criteria) await user.click(choose(c.label));
    await user.click(button("Guardar"));
    expect(await screen.findByRole("heading", { name: "Práctica guardada" })).toBeInTheDocument();
    expect(backend.callsTo("learn_record_practice")[0]!.args.input).toMatchObject({ promptId: 604, attempt: { answer: { responses: ["Y siempre llega a las tres y cinco."], rubric: { original: true, correct: true, varied: true } } } });
  });
});

describe("Audio", () => {
  it("reads aloud with a voice of the computer, and again more slowly", async () => {
    const speak = withVoice();
    const s = stepsOf("dictation")[0]!;
    const { user, backend } = await setup([s]);
    expect(backend.callsTo("learn_start_session")[0]!.args.input).toMatchObject({ audio: true });
    // It speaks in an effect, which a busy machine runs after the step is on screen.
    await waitFor(() => expect(speak).toHaveBeenCalledWith(expect.objectContaining({ text: s.speak, rate: 0.9 })));
    await user.click(button("Más despacio"));
    expect(speak).toHaveBeenLastCalledWith(expect.objectContaining({ rate: 0.6 }));
    await user.type(screen.getByRole("textbox"), `${s.answer}{Enter}`);
    expect(await screen.findByRole("status")).toHaveTextContent("Correcto");
  });

  it("listen: only the sound, never the text, until it is answered", async () => {
    withVoice();
    const s = stepsOf("listen")[0]!;
    const { user } = await setup([s]);
    expect(screen.queryByText(s.speak!)).not.toBeInTheDocument();
    await user.click(choose(option(s, true)));
    expect(await screen.findByRole("status")).toHaveTextContent(s.answer);
  });

  it("asks for a session without audio when there is no local voice", async () => {
    const { backend } = await setup([cardStep()]);
    expect(backend.callsTo("learn_start_session")[0]!.args.input).toMatchObject({ audio: false });
  });
});

describe("Reviews of the day", () => {
  it("asks each due question and dates it again", async () => {
    const { user, backend } = await setup([], { target: { kind: "review" } });
    const n = SAMPLE.queue.items.length;
    expect(screen.getByText(`1 de ${n}`)).toBeInTheDocument();
    for (let i = 0; i < n; i++) {
      await user.click(button("Ver la respuesta"));
      await user.click(button("Me salió"));
    }
    expect(await screen.findByRole("heading", { name: `Has recordado ${n} de ${n} sin mirar` })).toBeInTheDocument();
    expect(backend.callsTo("learn_record_review")).toHaveLength(n);
    expect(backend.callsTo("learn_record_review")[0]!.args.input).toMatchObject({ origin: "review", focusSessionId: null });
  });

  it("only says recalled of what was answered without looking, and right", async () => {
    const [a, b, c] = structuredClone(SAMPLE.queue.items);
    Object.assign(a!.prompt, { questionType: "multiple_choice", options: [a!.prompt.answer, "Otra cosa"] });
    const { user } = await setup([], { target: { kind: "review" }, handlers: { learn_get_review_queue: () => ({ ...SAMPLE.queue, items: [a, b, c] }) } });
    await user.click(choose(a!.prompt.answer));
    await next(user);
    await user.click(button("Ver la respuesta"));
    await user.click(button("A medias"));
    await user.click(button("Ver la respuesta"));
    await user.click(button("Me salió"));
    expect(await screen.findByRole("heading", { name: "Has recordado 1 de 2 sin mirar" })).toBeInTheDocument();
  });

  it("keeps the kind of each question", () => {
    const q = SAMPLE.queue.items[0]!;
    const as = (p: Partial<typeof q.prompt>) => reviewStep({ ...q, prompt: { ...q.prompt, ...p } });
    expect(as({}).format).toBe("recall");
    expect(as({ questionType: "multiple_choice", options: ["a", q.prompt.answer] })).toMatchObject({ format: "choice", correct: [q.prompt.answer] });
    expect(as({ questionType: "cloze" })).toMatchObject({ format: "gap", accepted: [q.prompt.answer] });
    const t = as({ questionType: "timeline_reconstruction", context: { items: [{ id: 1, title: "A" }, { id: 2, title: "B" }, { id: 3, title: "C" }] } });
    expect(t.format).toBe("timeline");
    expect(t.correct).toEqual(["1", "2", "3"]);
    expect(t.options.map((o) => o.id)).not.toEqual(t.correct);
  });

  it("repeats what was missed before the final production", () => {
    const [a, b, use] = [stepsOf("translate")[0]!, stepsOf("translate")[1]!, stepsOf("speak")[0]!];
    const steps = withRepeat([a, b, { ...use, phase: "use" }], 0);
    expect(steps.map((s) => s.id)).toEqual([a.id, b.id, `${a.id}-again`, use.id]);
    expect(steps[2]!.record).toEqual({ kind: "none" });
  });
});
