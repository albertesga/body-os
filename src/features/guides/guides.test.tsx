import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockPlanState } from "../../test/planFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { PlanScreen } from "../plan/PlanScreen";

async function openGuide(name: string, handlers: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const plan = mockPlanState({ withPlan: true, today: "2026-12-10" });
  const backend = mockBackend({ profile: PROFILE }, { ...mockWorkoutState().handlers, ...plan.handlers, ...handlers });
  render(<PlanScreen today="2026-12-10" onStarted={() => {}} onOpenWorkout={() => {}} onOpenCredits={() => {}} />);
  const user = userEvent.setup();
  const section = await screen.findByRole("region", { name: "Recomendaciones para mejorar" });
  await user.click(await within(section).findByRole("button", { name: new RegExp(`^${name}`) }));
  return { user, backend, guide: screen.getByRole("dialog", { name }) };
}

describe("Training guides", () => {
  it("offers the five purposes in Plan", async () => {
    const { guide } = await openGuide("Mejorar en el pádel");
    expect(guide).toBeInTheDocument();
    for (const name of [/^Ganar músculo/, /^Ganar fuerza/, /^Longevidad/, /^Ganar flexibilidad/]) expect(screen.getByRole("button", { name })).toBeInTheDocument();
  });

  it("says what to do, what for and how much, with the warnings before the routines", async () => {
    const { user, guide } = await openGuide("Mejorar en el pádel");
    const note = within(guide).getByRole("note", { name: "Antes de empezar" });
    const routine = within(guide).getByRole("article", { name: "Pádel: fuerza" });
    expect(note).toHaveTextContent("consulta a un profesional sanitario");
    expect(note.compareDocumentPosition(routine) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(note.closest("details")).toBeNull();
    expect(within(routine).getByText("2 días por semana")).toBeInTheDocument();
    expect(within(routine).getByRole("button", { name: /Sentadilla búlgara.*Frenar y volver a salir.*2 × 8–15 · deja 3 en reserva/ })).toBeInTheDocument();

    await user.click(within(guide).getByRole("button", { name: "Saltos y pies rápidos" }));
    expect(within(guide).getByRole("article", { name: "Pádel: saltos y pies rápidos" })).toHaveTextContent("El saltito justo antes de que golpee el rival");
    expect(within(guide).queryByRole("article", { name: "Pádel: fuerza" })).toBeNull();
  });

  it("tells studies from practice, and that the jump studies are from tennis", async () => {
    const { guide } = await openGuide("Mejorar en el pádel");
    const idea = (title: string) => within(guide).getByText(title).closest("li")!;
    expect(idea("Pocos saltos, y descansado")).toHaveTextContent(/En tenistas.*En pádel hay muy poco.*Deng 2022.*Sáez de Villarreal 2023/);
    expect(idea("Pierna fuerte, lejos del partido")).toHaveTextContent("Criterio práctico");
    expect(within(guide).getByText("De dónde sale").closest("details")).toHaveTextContent("10.3389/fphys.2022.1024418");
  });

  it("opens the sheet of an exercise and comes back to the guide", async () => {
    const { user, guide } = await openGuide("Mejorar en el pádel");
    await user.click(within(guide).getByRole("button", { name: /^Zancada lateral/ }));
    await user.click(await screen.findByRole("button", { name: "Cerrar ficha" }));
    expect(screen.getByRole("dialog", { name: "Mejorar en el pádel" })).toBeInTheDocument();
  });

  it("adds a routine with one tap and then offers to place it in the typical week", async () => {
    const { user, backend, guide } = await openGuide("Mejorar en el pádel");
    await user.click(within(guide).getByRole("button", { name: "Añadir a mis rutinas" }));
    expect(await within(guide).findByText("Ya está en tus rutinas")).toBeInTheDocument();
    expect(backend.callsTo("add_guide_routine")[0]!.args).toEqual({ guideId: "padel", routineId: "padel-strength" });
    expect(within(guide).queryByRole("button", { name: "Añadir a mis rutinas" })).toBeNull();

    await user.click(within(guide).getByRole("button", { name: "Ponerla en mi semana" }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(await screen.findByRole("heading", { level: 1, name: "Tu semana tipo" })).toHaveFocus();
    expect(await screen.findByText("Sin día fijo: Pádel: fuerza. Pulsa + en el día que quieras.")).toBeInTheDocument();
    expect(await screen.findByRole("article", { name: "Pádel: fuerza" })).toBeInTheDocument();
  });

  it("asks for heavy loads in the strength guide, after the warning about them", async () => {
    const { guide } = await openGuide("Ganar fuerza");
    const note = within(guide).getByRole("note", { name: "Antes de empezar" });
    expect(note).toHaveTextContent("Antes de usar cargas altas");
    const squat = within(guide).getByRole("button", { name: /^Sentadilla trasera con barra.*3 × 3–6 · ≥80 % 1RM/ });
    expect(note.compareDocumentPosition(squat) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("keeps strength and stretching in the flexibility guide, with their own amounts", async () => {
    const { user, guide } = await openGuide("Ganar flexibilidad");
    expect(within(guide).getByRole("note", { name: "Antes de empezar" })).toHaveTextContent(/hormigueo.*Ve a urgencias.*Consulta antes a un profesional sanitario.*hernia, ciática/);
    const idea = (title: string) => within(guide).getByText(title).closest("li")!;
    expect(idea("Fuerza con todo el recorrido")).toHaveTextContent(/no se ve una diferencia clara.*Alizadeh 2023/);
    expect(idea("Espalda baja y giro: muy pocas")).toHaveTextContent(/muy pocos ensayos.*Criterio práctico/);

    const routine = (name: string) => within(guide).getByRole("article", { name });
    expect(within(routine("Flexibilidad: fuerza")).getByRole("button", { name: /^Peso muerto rumano con mancuernas.*3 × 8 · deja 3 en reserva/ })).toBeInTheDocument();
    expect(routine("Flexibilidad: fuerza")).not.toHaveTextContent("Jefferson");
    await user.click(within(guide).getByRole("button", { name: "Estiramientos" }));
    expect(within(routine("Flexibilidad: estiramientos")).getByRole("button", { name: /^Estiramiento de isquios con pie elevado.*3 × 45–60 s/ })).toBeInTheDocument();
    await user.click(within(guide).getByRole("button", { name: "Giro y espalda" }));
    expect(within(routine("Flexibilidad: giro y espalda")).getByRole("button", { name: /^Libro abierto.*2 × 8/ })).toBeInTheDocument();
  });

  it("says inside the guide when it cannot be read again after adding", async () => {
    let reads = 0;
    const plan = mockPlanState({ withPlan: true, today: "2026-12-10" });
    const { user, guide } = await openGuide("Ganar fuerza", {
      get_training_guides: () => {
        reads += 1;
        if (reads > 1) throw { kind: "storage", message: "No se han podido leer los datos." };
        return plan.handlers.get_training_guides!({});
      },
    });
    await user.click(within(guide).getByRole("button", { name: "Añadir a mis rutinas" }));
    expect(await within(guide).findByRole("alert")).toHaveTextContent("No se han podido leer los datos.");
  });

  it("can be added again after removing it", async () => {
    const { user, guide } = await openGuide("Ganar fuerza");
    await user.click(within(guide).getByRole("button", { name: "Añadir a mis rutinas" }));
    await within(guide).findByText("Ya está en tus rutinas");
    await user.click(within(guide).getByRole("button", { name: "Cerrar guía" }));
    await user.click(await screen.findByRole("button", { name: "Quitar Fuerza: sesión A" }));
    await waitFor(() => expect(screen.queryByRole("article", { name: "Fuerza: sesión A" })).toBeNull());
    await user.click(screen.getByRole("button", { name: /^Ganar fuerza/ }));
    expect(await screen.findByRole("button", { name: "Añadir a mis rutinas" })).toBeEnabled();
  });

  it("shows why a routine could not be added, and what the equipment leaves out", async () => {
    const plan = mockPlanState({ withPlan: true, today: "2026-12-10" });
    const all = plan.handlers.get_training_guides!({}) as { guides: { routines: { missing: string[]; light: boolean }[] }[] };
    all.guides[0]!.routines[0]!.missing = ["wrist-extension"];
    all.guides[0]!.routines[0]!.light = true;
    const { user, guide } = await openGuide("Mejorar en el pádel", {
      get_training_guides: () => all,
      add_guide_routine: () => {
        throw { kind: "validation", field: "routine_id", message: "Ya tienes esta rutina en Mis rutinas." };
      },
    });
    expect(within(guide).getByText(/^Falta Extensión de muñeca.*: no encaja con tu material o tu nivel/)).toBeInTheDocument();
    expect(within(guide).getByText(/^Sin pesas no hay carga suficiente/)).toBeInTheDocument();
    const add = within(guide).getByRole("button", { name: "Añadir a mis rutinas" });
    await user.click(add);
    expect(add).toHaveFocus();
    expect(await within(guide).findByRole("alert")).toHaveTextContent("Ya tienes esta rutina");
  });
});
