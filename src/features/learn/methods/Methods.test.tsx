import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { AttemptInput } from "../../../ipc/bindings/learn/AttemptInput";
import type { SkillPlanInput } from "../../../ipc/bindings/learn/SkillPlanInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { MethodLayer, type MethodTarget } from "./MethodLayer";
import { MethodsLayer } from "./MethodsLayer";
import { PlansLayer, type PlanSeed } from "./PlansLayer";
import { WorksLayer } from "./WorksLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const labelOf = (domainId: string, key: string) => [...TOOLS.methods[domainId]!.methods, ...TOOLS.coreMethods].find((m) => m.key === key)!.label;

async function open(target: MethodTarget, handlers?: Handlers) {
  const b = learnBackend(handlers);
  const on = { onClose: vi.fn(), onOpenCard: vi.fn(), onPlan: vi.fn() };
  render(<MethodLayer target={target} {...on} />);
  await screen.findByRole("dialog", { name: labelOf(target.domainId, target.methodKey) });
  return { ...b, ...on, sent: () => b.backend.callsTo("learn_submit_exercise").map((c) => c.args.input as AttemptInput) };
}

describe("Methods", () => {
  it("lists the ones of each theme with what supports them", async () => {
    const { user } = learnBackend();
    const onOpenMethod = vi.fn();
    render(<MethodsLayer state={LEARN_READY} domainId="english" onClose={vi.fn()} onOpenMethod={onOpenMethod} />);
    const recall = await screen.findByRole("button", { name: /^Recuperación de significado/ });
    expect(recall).toHaveTextContent("Respaldo sólido");
    expect(button(/^Práctica de colocaciones/)).toHaveTextContent("Costumbre práctica");
    await user.click(button("Retórica"));
    await user.click(await screen.findByRole("button", { name: /^Construir un argumento/ }));
    expect(onOpenMethod).toHaveBeenCalledWith("rhetoric", "rh_build_argument");
  });

  it("tells a custom from a method with studies", async () => {
    const { user } = await open({ domainId: "english", methodKey: "en_meaning_recall" });
    expect(screen.getByText("Respaldo sólido")).toBeInTheDocument();
    await user.click(screen.getByText("3 estudios"));
    expect(screen.getAllByText(/^Apoya: /).length).toBe(3);
  });

  it("one without studies says that it is a custom", async () => {
    await open({ domainId: "english", methodKey: "en_collocations" });
    expect(screen.getByText("Costumbre práctica")).toBeInTheDocument();
    expect(screen.queryByText(/estudios?$/)).not.toBeInTheDocument();
  });

  it("says which cards are missing instead of opening an empty exercise", async () => {
    const { user } = await open({ domainId: "english", methodKey: "en_listening" });
    await user.click(button("Empezar"));
    const missing = await screen.findByText("Faltan tarjetas para este ejercicio");
    expect(missing.closest("p")).toHaveTextContent("Hace falta una tarjeta compatible");
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
  });

  it("can be asked for every week", async () => {
    const { user, onPlan } = await open({ domainId: "rhetoric", methodKey: "rh_build_argument" });
    await user.click(button("Repetir esto cada semana"));
    expect(onPlan).toHaveBeenCalledWith("rhetoric", "rh_build_argument");
  });
});

describe("Exercises", () => {
  it("recalling: the answer is hidden until it is tried, and the user judges it", async () => {
    const { user, sent } = await open({ domainId: "english", methodKey: "en_meaning_recall", start: true });
    await user.type(await screen.findByLabelText("Tu respuesta (opcional)"), "encantado");
    expect(screen.queryByText("Encantado de conocerte")).not.toBeInTheDocument();
    await user.click(button("Ver la respuesta"));
    expect(await screen.findByText("Encantado de conocerte")).toBeInTheDocument();
    expect(sent()).toHaveLength(0);
    // Once seen, it can't be written again.
    expect(screen.queryByLabelText("Tu respuesta (opcional)")).not.toBeInTheDocument();
    await user.keyboard("3");
    expect(await screen.findByText(/^Guardado/)).toBeInTheDocument();
    expect(sent()[0]).toMatchObject({ domainId: "english", methodKey: "en_meaning_recall", itemIds: [5001], seed: 7, answer: { text: "encantado", selfOutcome: "success" } });
  });

  it("choosing: the app checks it", async () => {
    const { user, sent } = await open({ domainId: "english", methodKey: "en_collocations", start: true });
    expect(await screen.findByRole("button", { name: "Comprobar" })).toBeDisabled();
    await user.click(button("do the household chores"));
    await user.click(button("Comprobar"));
    expect(await screen.findByText("Correcto")).toBeInTheDocument();
    expect(sent()[0]!.answer.choice).toBe("do the household chores");
  });

  it("ordering: moves the cards and then sees their dates", async () => {
    const { user, sent } = await open({ domainId: "history", methodKey: "hi_timeline", start: true });
    const down = await screen.findByRole("button", { name: "Bajar Cautiverio de Babilonia" });
    await user.click(down);
    await user.click(button("Comprobar"));
    const right = await screen.findByRole("list", { name: "Orden correcto" });
    expect(within(right).getAllByRole("listitem")[0]).toHaveTextContent("Sargón de Acad reinó c. 2335–2279 a. C.");
    expect(sent()[0]!.answer.order.slice(0, 2)).toEqual([5085, 55]);
  });

  it("in parts: fills them, compares and judges it with the criteria of the method", async () => {
    const { user, sent } = await open({ domainId: "rhetoric", methodKey: "rh_build_argument", start: true });
    expect(await screen.findByRole("button", { name: "Comparar" })).toBeDisabled();
    await user.type(screen.getByLabelText("Afirmación"), "Hay que caminar más");
    await user.type(screen.getByLabelText("Datos"), "Uno{Enter}Dos");
    await user.click(button("Comparar"));
    await user.click(await screen.findByRole("checkbox", { name: "Afirmación clara" }));
    await user.click(screen.getByRole("checkbox", { name: "Datos que la apoyan" }));
    await user.click(button("Guardar"));
    expect(await screen.findByText("Guardado: cumple 2 de 5")).toBeInTheDocument();
    expect(sent()[0]!.answer).toMatchObject({ fields: { claim: "Hay que caminar más", data: ["Uno", "Dos"] }, rubric: { claim: true, data: true, warrant: false, qualifier: false, rebuttal: false } });
    // What is saved can't be changed: only another one can be done.
    expect(screen.queryByRole("textbox")).not.toBeInTheDocument();
    expect(button("Otro")).toBeInTheDocument();
  });

  it("completing: writes what is missing and then sees the whole sentence", async () => {
    const { user, sent } = await open({ domainId: "english", methodKey: "en_context_recall", start: true });
    expect(await screen.findByText("____, where's the station?")).toBeInTheDocument();
    await user.type(screen.getByLabelText("Tu respuesta (opcional)"), "excuse me");
    expect(screen.queryByText("Excuse me, where's the station?")).not.toBeInTheDocument();
    await user.click(button("Ver la respuesta"));
    expect(await screen.findByText("Excuse me, where's the station?")).toBeInTheDocument();
    await user.keyboard("3");
    await waitFor(() => expect(sent()[0]!.answer).toMatchObject({ text: "excuse me", selfOutcome: "success" }));
  });

  it("several answers: writes as many as wanted", async () => {
    const { user, sent } = await open({ domainId: "english", methodKey: "ge_example_generation", start: true });
    expect(await screen.findByRole("button", { name: "Comparar" })).toBeDisabled();
    await user.type(screen.getByLabelText("Ejemplo 1"), "A table for four");
    await user.type(screen.getByLabelText("Ejemplo 2"), "A room for two");
    await user.click(button("Añadir otra"));
    await user.type(screen.getByLabelText("Ejemplo 3"), "A seat for one");
    await user.click(button("Comparar"));
    await user.click(await screen.findByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(sent()[0]!.answer.responses).toEqual(["A table for four", "A room for two", "A seat for one"]));
  });

  it("speaking: with its time and without recording anything", async () => {
    const { user, sent } = await open({ domainId: "english", methodKey: "en_pronunciation", start: true });
    expect(await screen.findByText("No se graba nada: habla en voz alta y apunta después.")).toBeInTheDocument();
    await user.click(button("Comparar"));
    await user.click(await screen.findByRole("button", { name: "Guardar" }));
    await waitFor(() => expect(sent()).toHaveLength(1));
  });

  it("a note of humour becomes a card too", async () => {
    const { user, onOpenCard } = await open({ domainId: "humor", methodKey: "hu_observation_log", start: true });
    const [first] = await screen.findAllByRole("textbox");
    await user.type(first!, "La cola del súper");
    await user.click(button("Comparar"));
    await user.click(await screen.findByRole("button", { name: "Guardar" }));
    expect(await screen.findByText("También la tienes como tarjeta.")).toBeInTheDocument();
    await user.click(button("Ver la tarjeta"));
    expect(onOpenCard).toHaveBeenCalled();
  });

  it("asks before leaving what is written and not saved", async () => {
    const { user, onClose } = await open({ domainId: "rhetoric", methodKey: "rh_build_argument", start: true });
    await user.type(await screen.findByLabelText("Afirmación"), "Algo");
    await user.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
    await user.click(button("Seguir aquí"));
    expect(screen.getByLabelText("Afirmación")).toHaveValue("Algo");
    await user.keyboard("{Escape}");
    await user.click(button("Salir sin guardar"));
    expect(onClose).toHaveBeenCalled();
  });
});

describe("Practices that come back", () => {
  const openPlans = async (seed?: PlanSeed, handlers?: Handlers) => {
    const b = learnBackend(handlers);
    const onPractise = vi.fn();
    render(<PlansLayer state={LEARN_READY} seed={seed} onClose={vi.fn()} onPractise={onPractise} />);
    await screen.findByRole("button", { name: seed ? "Guardar" : "Añadir una práctica" });
    return { ...b, onPractise, saved: () => b.backend.callsTo("learn_save_practice_plan").map((c) => c.args as { id: number | null; input: SkillPlanInput }) };
  };

  it("says what is due and why, and starts it", async () => {
    const failed = structuredClone(TOOLS.plans);
    Object.assign(failed.plans[0]!, { lastOutcome: "fail", lastPracticedAt: "2026-12-08T10:00:00Z" });
    const { user, onPractise } = await openPlans(undefined, { learn_get_practice_plans: () => failed });
    expect(screen.getByText(/La última vez no te salió y por eso vuelve antes, el 8 de diciembre/)).toBeInTheDocument();
    expect(screen.getByText(/Lo que no hagas no se acumula\./)).toBeInTheDocument();
    await user.click(button("Practicar Speaking"));
    expect(onPractise).toHaveBeenCalledWith({ domainId: "english", methodKey: "en_speaking", start: true, repeats: null });
  });

  it("adds one several times a week", async () => {
    const { user, saved } = await openPlans();
    await user.click(button("Añadir una práctica"));
    await user.click(button("Construcción de argumentos"));
    // The group of its buttons, inside the one of the question.
    await user.click(within(screen.getAllByRole("group", { name: "Cuántas veces por semana" }).at(-1)!).getByRole("button", { name: "4" }));
    await user.type(screen.getByLabelText("Para qué (si quieres)"), "Las reuniones");
    await user.click(button("Guardar"));
    await waitFor(() => expect(saved()).toHaveLength(1));
    expect(saved()[0]).toEqual({
      id: null,
      input: { skillKey: "argument_building", domainId: "rhetoric", goal: "Las reuniones", frequencyPerWeek: 4, difficulty: 2, assessmentKey: "rh_toulmin_rubric", targetRepetitions: null },
    });
    expect(await screen.findByText("Construcción de argumentos")).toBeInTheDocument();
  });

  it("starts from the method it was asked from", async () => {
    await openPlans({ domainId: "rhetoric", methodKey: "rh_build_argument" });
    expect(await screen.findByRole("button", { name: "Construcción de argumentos" })).toHaveAttribute("aria-pressed", "true");
  });

  it("can be stopped, and then nothing is due", async () => {
    const { user } = await openPlans();
    await user.click(button("Parar Speaking"));
    expect(await screen.findByRole("button", { name: "Seguir con Speaking" })).toBeInTheDocument();
    expect(screen.getByText(/Parada\./)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Practicar Speaking" })).not.toBeInTheDocument();
  });
});

describe("What the user has done", () => {
  it("is together by theme, newest first", async () => {
    const said = (attemptId: number, day: string) => ({ kind: "production", attemptId, methodLabel: "Construir un argumento (Toulmin)", prompt: "Caminar", texts: [`Texto ${attemptId}`], occurredAt: `${day}T10:00:00Z` });
    const { user } = learnBackend({ learn_get_portfolio: (a) => (a.domainId === "rhetoric" ? [said(1, "2026-12-01"), said(3, "2026-12-09"), said(2, "2026-12-05")] : []) });
    render(<WorksLayer state={LEARN_READY} onClose={vi.fn()} onOpenCard={vi.fn()} />);
    expect(await screen.findByText(/^Aquí se guardan los textos y los discursos/)).toBeInTheDocument();
    await user.click(button("Retórica"));
    await screen.findByText("Texto 3");
    expect(screen.getAllByText(/^Texto \d$/).map((p) => p.textContent)).toEqual(["Texto 3", "Texto 2", "Texto 1"]);
    expect(screen.getByText("9 de diciembre de 2026", { exact: false })).toBeInTheDocument();
  });
});
