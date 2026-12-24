import { render, screen, waitFor, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { Goal } from "../../../ipc/bindings/learn/Goal";
import type { GoalInput } from "../../../ipc/bindings/learn/GoalInput";
import { learnBackend, type Handlers } from "../../../test/learnBackend";
import { LEARN_READY } from "../../../test/learnFixtures";
import { TOOLS } from "../../../test/learnToolsFixtures";
import { GoalLayer } from "./GoalLayer";
import { GoalsBlock } from "./GoalsBlock";
import { NewGoalLayer } from "./NewGoalLayer";
import { PastGoalsLayer } from "./PastGoalsLayer";

const button = (name: string | RegExp) => screen.getByRole("button", { name });
const [WORDS, STORIES, TIMELINE] = TOOLS.goals.goals as [Goal, Goal, Goal];

async function openGoal(g: Goal, handlers?: Handlers) {
  const b = learnBackend(handlers);
  const onClose = vi.fn();
  const view = render(<GoalLayer id={g.id} state={LEARN_READY} onClose={onClose} />);
  await screen.findByRole("heading", { name: g.title });
  return { ...b, onClose, view, goal: () => b.tools.goals.find((x) => x.id === g.id)! };
}

describe("Adding a goal", () => {
  async function open(handlers?: Handlers) {
    const b = learnBackend(handlers);
    const onClose = vi.fn();
    render(<NewGoalLayer state={LEARN_READY} onClose={onClose} />);
    await screen.findByRole("list", { name: "Ideas" });
    return { ...b, onClose, sent: () => b.backend.callsTo("learn_save_goal").map((c) => c.args.input as GoalInput) };
  }

  it("adds an idea with one press and takes it back with another", async () => {
    const { user, tools, sent } = await open();
    await user.click(button("Añadir «Usar 6 modismos»"));
    const row = (await screen.findByRole("button", { name: "Deshacer «Usar 6 modismos»" })).closest("li")!;
    expect(row).toHaveTextContent("En marcha");
    expect(sent()[0]).toMatchObject({ domainId: "english", targetValue: 6, measureKind: "cards_status", measure: { minStatus: "applied" } });
    await user.click(button("Deshacer «Usar 6 modismos»"));
    expect(await screen.findByRole("button", { name: "Añadir «Usar 6 modismos»" })).toBeInTheDocument();
    expect(tools.goals.at(-1)!.status).toBe("dropped");
  });

  it("does not offer again one that is under way", async () => {
    await open();
    expect(screen.getByText(WORDS.title).closest("li")).toHaveTextContent("En marcha");
    expect(screen.queryByRole("button", { name: `Añadir «${WORDS.title}»` })).not.toBeInTheDocument();
  });

  it("proposes to remember a whole topic", async () => {
    const { user, sent } = await open();
    await user.click(button("Historia"));
    await user.selectOptions(screen.getByRole("combobox", { name: "Recordar un tema entero" }), "Egipto");
    await user.click(button(/^Añadir «.*Egipto/));
    await waitFor(() => expect(sent()).toHaveLength(1));
    expect(sent()[0]!.measure.topicId).toBe(TOOLS.organization.topics.find((t) => t.name === "Egipto")!.id);
  });

  it("makes one of the user, that tells using from remembering", async () => {
    const { user, sent, onClose } = await open();
    await user.click(button("Crear la mía"));
    await user.keyboard("Usar 20 expresiones");
    await user.selectOptions(screen.getByRole("combobox", { name: "Qué cuenta" }), "Tarjetas que uso de verdad");
    await user.selectOptions(await screen.findByRole("combobox", { name: "De qué tipo" }), "Expresión");
    const howMany = screen.getByRole("textbox", { name: "Cuántas" });
    await user.clear(howMany);
    await user.type(howMany, "20");
    await user.type(screen.getByLabelText("Para cuándo (si quieres)"), "2027-02-14");
    await user.click(screen.getByText("Pasos intermedios"));
    await user.click(button("Añadir un paso"));
    await user.type(screen.getByRole("textbox", { name: "Paso 1" }), "Las 5 primeras");
    await user.type(screen.getByRole("textbox", { name: "Cantidad del paso 1" }), "5");
    await user.click(button("Guardar la meta"));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    expect(sent()[0]).toMatchObject({
      title: "Usar 20 expresiones",
      targetValue: 20,
      unit: "tarjetas",
      deadlineOn: "2027-02-14",
      measureKind: "cards_status",
      measure: { minStatus: "applied", cardTypeKey: "expression" },
      milestones: [{ id: null, title: "Las 5 primeras", targetValue: 5 }],
    });
  });

  it("counts what the user writes down, and says why it is not saved", async () => {
    const { user, sent, onClose } = await open();
    await user.click(button("Crear la mía"));
    await user.selectOptions(screen.getByRole("combobox", { name: "Qué cuenta" }), "Lo que apunto yo");
    expect(screen.getByRole("textbox", { name: "De qué se cuentan" })).toHaveValue("veces");
    await user.click(button("Guardar la meta"));
    expect(await screen.findByRole("alert")).toHaveTextContent("Escribe un título");
    expect(sent()[0]).toMatchObject({ measureKind: "manual_checks", measure: { minStatus: null } });
    expect(onClose).not.toHaveBeenCalled();
  });
});

describe("A goal", () => {
  it("says where its number comes from and what the date asks for", async () => {
    await openGoal(WORDS);
    expect(screen.getByText("10").closest("p")).toHaveTextContent("10 de 50 tarjetas");
    expect(screen.getByText("Cuenta las tarjetas que has recordado sin mirar.")).toBeInTheDocument();
    expect(screen.getByText("Para el 14 de febrero de 2027, en 66 días: unas 4,2 por semana.")).toBeInTheDocument();
  });

  it("a date gone by takes nothing away: it asks for another one", async () => {
    const late: Goal = { ...WORDS, deadlineOn: "2026-12-01", deadline: { state: "passed" } };
    const { user, backend } = await openGoal(late, { learn_get_goals: () => ({ goals: [late], templates: [] }) });
    expect(screen.getByText("La fecha era el 1 de diciembre de 2026. Puedes poner otra.")).toBeInTheDocument();
    expect(screen.queryByText(/retras|tarde|fallad/i)).not.toBeInTheDocument();
    await user.click(button("Poner otra fecha"));
    const day = screen.getByLabelText("Para cuándo (si quieres)");
    await user.clear(day);
    await user.type(day, "2027-03-01");
    await user.click(button("Guardar la meta"));
    await waitFor(() => expect(backend.callsTo("learn_save_goal")).toHaveLength(1));
    // The rest of the goal goes as it was.
    expect(backend.callsTo("learn_save_goal")[0]!.args).toMatchObject({ id: WORDS.id, input: { title: WORDS.title, targetValue: 50, deadlineOn: "2027-03-01", startedOn: WORDS.startedOn } });
  });

  it("can wait and go on", async () => {
    const { user, goal } = await openGoal(WORDS);
    await user.click(button("Pausar"));
    expect(await screen.findByRole("button", { name: "Seguir con ella" })).toBeInTheDocument();
    expect(goal().status).toBe("paused");
    await user.click(button("Seguir con ella"));
    await waitFor(() => expect(goal().status).toBe("active"));
  });

  it("the steps without an amount are marked by hand", async () => {
    const { user } = await openGoal(WORDS);
    expect(screen.getByRole("checkbox", { name: "Las 20 primeras (20)" })).not.toBeChecked();
    await user.click(screen.getByRole("checkbox", { name: "Contárselo a alguien" }));
    await waitFor(() => expect(screen.getByRole("checkbox", { name: "Contárselo a alguien" })).toBeChecked());
  });

  it("of the ones written down, adds one, corrects it and is reached", async () => {
    const { user, goal } = await openGoal(TIMELINE);
    expect(button("Apuntarlo")).toBeDisabled();
    await user.type(screen.getByRole("textbox", { name: "Qué has hecho" }), "De Hammurabi a Darío");
    await user.click(button("Apuntarlo"));
    expect(await screen.findByText("Has llegado")).toBeInTheDocument();
    await user.click(button("Quitar «De Hammurabi a Darío»"));
    await waitFor(() => expect(screen.queryByText("Has llegado")).not.toBeInTheDocument());
    await user.type(screen.getByRole("textbox", { name: "Qué has hecho" }), "Otra vez");
    await user.click(button("Apuntarlo"));
    await user.click(await screen.findByRole("button", { name: "Darla por conseguida" }));
    expect(await screen.findByText("Conseguida.")).toBeInTheDocument();
    expect(goal().status).toBe("achieved");
  });

  it("one left can be found and taken up again", async () => {
    const { user, onClose, view, goal } = await openGoal(STORIES);
    await user.click(button("Dejarla"));
    await waitFor(() => expect(onClose).toHaveBeenCalled());
    view.unmount();
    const onOpen = vi.fn();
    const past = render(<PastGoalsLayer onClose={vi.fn()} onOpen={onOpen} />);
    await user.click(await screen.findByRole("button", { name: /^Contar 3 anécdotas\s*La dejaste, 0 de 3$/ }));
    expect(onOpen).toHaveBeenCalledWith(STORIES.id);
    past.unmount();
    render(<GoalLayer id={STORIES.id} state={LEARN_READY} onClose={onClose} />);
    await user.click(await screen.findByRole("button", { name: "Retomarla" }));
    await waitFor(() => expect(goal().status).toBe("active"));
  });
});

describe("Goals in Avance", () => {
  it("shows the ones under way, and the others one press away", async () => {
    const on = { onOpen: vi.fn(), onAdd: vi.fn(), onPast: vi.fn() };
    const { user } = learnBackend();
    render(<GoalsBlock goals={{ goals: [WORDS, { ...STORIES, status: "paused" }, { ...TIMELINE, status: "dropped" }], templates: [] }} {...on} />);
    expect(button(/^Contar 3 anécdotas/)).toHaveTextContent("En pausa");
    expect(screen.queryByText(TIMELINE.title)).not.toBeInTheDocument();
    await user.click(button(/^Recordar 50 tarjetas de inglés/));
    expect(on.onOpen).toHaveBeenCalledWith(WORDS.id);
    await user.click(button("Ver las terminadas (1)"));
    expect(on.onPast).toHaveBeenCalled();
    expect(within(screen.getByRole("region", { name: "Tus metas" })).getByRole("button", { name: "Añadir una meta" })).toBeInTheDocument();
  });
});
