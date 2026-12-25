import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import { mockBackend } from "../../test/fixtures";
import { GOAL_CATALOG, completedSummary, lsitDetail, lsitSummary, MEDIA_BASE, sprintDetail, sprintSummary } from "../../test/goalsFixtures";
import type { GoalDetail } from "../../ipc/bindings/GoalDetail";
import type { TargetRef } from "../../ipc/bindings/TargetRef";
import { GoalsScreen } from "./GoalsScreen";
import { perfUnit } from "./labels";
import { Stopwatch } from "./Stopwatch";

const TODAY = "2026-12-10";

function setup(
  extra: Record<string, (a: Record<string, unknown>) => unknown> = {},
  onRecordResult?: (t: TargetRef) => void,
  initialGoalId?: number,
) {
  const user = userEvent.setup();
  const backend = mockBackend(
    {},
    {
      get_goal_catalog: () => GOAL_CATALOG,
      list_goals: () => [lsitSummary(3), sprintSummary(), completedSummary()],
      get_goal: (a) => (a.goalId === 2 ? sprintDetail() : lsitDetail(3)),
      ...extra,
    },
  );
  render(<GoalsScreen today={TODAY} onRecordResult={onRecordResult} initialGoalId={initialGoalId} />);
  return { user, backend };
}

async function openLsit(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole("button", { name: "Abrir L-sit" }));
  return screen.findByRole("article", { name: "L-sit" });
}

describe("GoalsScreen", () => {
  it("opens the goal a recommendation points to", async () => {
    const { backend } = setup({}, undefined, 3);
    expect(await screen.findByRole("article", { name: "L-sit" })).toBeInTheDocument();
    expect(backend.calls.find((c) => c.cmd === "get_goal")?.args).toMatchObject({ goalId: 3 });
  });

  it("keeps the others in sight when one cannot be opened", async () => {
    let fails = true;
    const { user } = setup({
      get_goal: () => {
        if (fails) throw { kind: "storage", message: "No se ha podido leer el objetivo." };
        return lsitDetail(3);
      },
    });
    const open = await screen.findByRole("button", { name: "Abrir L-sit" });
    await user.click(open);
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido leer el objetivo.");
    expect(screen.getByRole("region", { name: "Otros objetivos" })).toBeInTheDocument();
    fails = false;
    await user.click(open);
    expect(await screen.findByRole("article", { name: "L-sit" })).toBeInTheDocument();
  });

  it("puts the main goal first, then the others and the completed ones, without gamification", async () => {
    setup();
    const main = await screen.findByRole("button", { name: "Abrir L-sit" });
    expect(main).toHaveTextContent("Fase 4 de 6");
    expect(main).toHaveTextContent("Lo siguiente: L-sit completo");
    expect(within(main).getByRole("progressbar")).toHaveAttribute("aria-valuetext", "3 de 6 fases");
    const others = screen.getByRole("region", { name: "Otros objetivos" });
    expect(within(others).getByRole("button", { name: /Abrir 10 m/ })).toHaveTextContent("Lo siguiente: 1,85 s");
    expect(within(others).getByRole("button", { name: /Abrir 10 m/ })).toHaveTextContent(/54 %.*Fase 2 de 3.*Prioridad baja/);
    const done = screen.getByRole("region", { name: "Retos completados" });
    expect(within(done).getByRole("button", { name: /Pino/ })).toHaveTextContent(/Completado/);
    expect(document.body.textContent).not.toMatch(/\bpuntos\b|\branking|\bracha|\binsignia/i);
  });

  it("starts a challenge from its picture without filling anything in", async () => {
    const { user, backend } = setup({ list_goals: () => [], create_goal: () => lsitDetail(0) });
    const catalogue = await screen.findByRole("list", { name: "Retos disponibles" });
    expect(within(catalogue).getAllByRole("button")).toHaveLength(GOAL_CATALOG.skills.length + GOAL_CATALOG.performance_templates.length);
    await user.click(within(catalogue).getByRole("button", { name: "L-sit" }));
    const layer = await screen.findByRole("dialog", { name: "Reto: L-sit" });
    expect(within(layer).getAllByRole("listitem").filter((li) => li.querySelector(".mark"))).toHaveLength(6);
    expect(within(layer).getByText("Progresión orientativa, sin fuente verificada")).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Empezar este reto" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    expect(backend.callsTo("create_goal")[0]!.args.input).toMatchObject({ kind: "skill", skill_id: "l-sit", priority: "medium", due_date: null, stages: [], initial_reached: 0 });
    expect(await screen.findByRole("article", { name: "L-sit" })).toBeInTheDocument();
  });

  it("shows the easiest challenges first, each with a picture that says what it is", async () => {
    const { user } = setup({ list_goals: () => [] });
    const catalogue = await screen.findByRole("list", { name: "Retos disponibles" });
    const tiles = within(catalogue).getAllByRole("button");
    const level = (t: HTMLElement) => ["Principiante", "Intermedio", "Avanzado"].findIndex((l) => t.textContent!.includes(l));
    const levels = tiles.slice(0, GOAL_CATALOG.skills.length).map(level);
    expect(levels).toEqual([...levels].sort());
    await waitFor(() => expect(tiles.slice(0, GOAL_CATALOG.skills.length).every((t) => t.querySelector(".art-frame"))).toBe(true));

    await user.click(within(catalogue).getByRole("button", { name: "Primera flexión" }));
    const layer = await screen.findByRole("dialog", { name: "Reto: Primera flexión" });
    expect(within(layer).getByText("En la imagen: Flexiones.")).toBeInTheDocument();
    expect(within(layer).getByText("Flexiones en la pared")).toBeInTheDocument();
    await user.click(within(layer).getByRole("button", { name: "Cerrar" }));
    await user.click(within(catalogue).getByRole("button", { name: "Dragon flag" }));
    expect(within(await screen.findByRole("dialog", { name: "Reto: Dragon flag" })).queryByText(/En la imagen/)).not.toBeInTheDocument();
  });

  it("says which exercise is in the picture of a challenge already started", async () => {
    const lsit = lsitDetail(2);
    const skill = GOAL_CATALOG.skills.find((s) => s.id === "front-lever")!;
    const detail: GoalDetail = { ...lsit, skill_def: skill, summary: { ...lsit.summary, goal: { ...lsit.summary.goal, skill_id: skill.id, title: "Front lever" } } };
    setup({ get_goal: () => detail }, undefined, 2);
    const art = await screen.findByRole("article", { name: "Front lever" });
    expect(await within(art).findByText("En la imagen: Dominada escapular.")).toBeInTheDocument();
  });

  it("knows the unit of every measurable goal", () => {
    for (const t of GOAL_CATALOG.performance_templates) for (const o of t.options) expect(perfUnit(o.ref_id), o.ref_id).not.toBeNull();
  });

  it("measures the waist instead of asking for attempts", async () => {
    const waist = sprintDetail();
    const target: TargetRef = { kind: "assessment", ref_id: "waist-circumference", side: "none" };
    const detail: GoalDetail = { ...waist, measurement: true, stop_text: null, summary: { ...waist.summary, goal: { ...waist.summary.goal, title: "Cintura", target_ref: target } } };
    const onRecord = vi.fn();
    const { user } = setup({ get_goal: () => detail }, onRecord, 2);
    const art = await screen.findByRole("article", { name: "Cintura" });
    expect(within(art).queryByText(/[Ii]ntento/)).not.toBeInTheDocument();
    expect(within(art).queryByText(/Sin plan para esta fase/)).not.toBeInTheDocument();
    expect(within(art).queryByRole("button", { name: "Editar plan" })).not.toBeInTheDocument();
    await user.click(within(art).getByRole("button", { name: "Apuntar medida" }));
    expect(onRecord).toHaveBeenCalledWith(target);
  });

  it("starts after the phases already mastered", async () => {
    const { user, backend } = setup({ list_goals: () => [], create_goal: () => lsitDetail(2) });
    await user.click(within(await screen.findByRole("list", { name: "Retos disponibles" })).getByRole("button", { name: "L-sit" }));
    await user.click(screen.getAllByRole("button", { name: /^Ya domino/ })[1]!);
    await user.click(screen.getByRole("button", { name: "Empezar este reto" }));
    await waitFor(() => expect(backend.callsTo("create_goal")[0]?.args.input).toMatchObject({ initial_reached: 2 }));
  });

  it("opens the detail of a challenge that is already active instead of repeating it", async () => {
    const { user, backend } = setup();
    const tile = await screen.findByRole("button", { name: "L-sit, ya es tu objetivo" });
    expect(tile).toHaveTextContent("En marcha");
    await user.click(tile);
    expect(await screen.findByRole("article", { name: "L-sit" })).toBeInTheDocument();
    expect(backend.callsTo("create_goal")).toHaveLength(0);
  });

  it("filters the catalogue by type", async () => {
    const { user } = setup();
    await user.click(await screen.findByRole("radio", { name: "Movilidad" }));
    const names = within(screen.getByRole("list", { name: "Retos disponibles" })).getAllByRole("button").length;
    expect(names).toBe(GOAL_CATALOG.skills.filter((s) => s.category === "mobility").length);
  });

  it("creates a skill goal from the catalog with an edited progression and an unverified-source label", async () => {
    const { user, backend } = setup({ create_goal: () => lsitDetail(0) });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    await user.click(screen.getByRole("radio", { name: "Un reto con cambios" }));
    const list = screen.getByRole("list", { name: "Habilidades de Calistenia" });
    expect(within(list).getAllByRole("button")).toHaveLength(GOAL_CATALOG.skills.filter((s) => s.category === "calisthenics").length);
    await user.click(within(list).getByRole("button", { name: /^L-sit/ }));
    expect(screen.getByText("Progresión orientativa, sin fuente verificada")).toBeInTheDocument();
    expect(screen.getByLabelText("Nombre de la etapa 5")).toHaveValue("L-sit de 10 segundos");
    await user.click(screen.getByRole("button", { name: "Añadir etapa" }));
    await user.type(screen.getByLabelText("Nombre de la etapa 7"), "L-sit de 30 segundos");
    await user.selectOptions(screen.getByLabelText("Ya domino"), "1");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    const input = backend.callsTo("create_goal")[0]!.args.input as Record<string, unknown>;
    expect(input).toMatchObject({ kind: "skill", skill_id: "l-sit", category: "calisthenics", initial_reached: 1, title: "L-sit" });
    expect((input.stages as unknown[]).length).toBe(7);
    expect(await screen.findByRole("article", { name: "L-sit" })).toBeInTheDocument();
  });

  it("creates a free goal with numeric milestones in SI", async () => {
    const { user, backend } = setup({ create_goal: () => lsitDetail(0) });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    // It starts by the simplest one, not by the list of challenges.
    expect(screen.getByRole("radio", { name: "Una cifra" })).toBeChecked();
    expect(screen.queryByRole("list", { name: /^Habilidades de/ })).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("Título"), "Salto de longitud");
    await user.selectOptions(screen.getByLabelText("Unidad"), "cm");
    await user.type(screen.getByLabelText("De dónde partes"), "180");
    await user.type(screen.getByLabelText("Adónde quieres llegar"), "220");
    await user.type(screen.getByLabelText(/Hitos/), "190; 200; 210");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    const input = backend.callsTo("create_goal")[0]!.args.input as Record<string, unknown>;
    expect(input).toMatchObject({ kind: "free", free: { unit: "cm", direction: "higher-better", start_si: 1.8, target_si: 2.2 } });
    expect(input.milestones).toEqual([1.9, 2, 2.1]);
  });

  it("a target below the start means that less is better", async () => {
    const { user, backend } = setup({ create_goal: () => lsitDetail(0) });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    await user.type(screen.getByLabelText("Título"), "5 km");
    await user.type(screen.getByLabelText("De dónde partes"), "1800");
    await user.type(screen.getByLabelText("Adónde quieres llegar"), "1800");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    expect(screen.getByRole("alert")).toHaveTextContent("El punto de partida y la meta son iguales.");
    await user.clear(screen.getByLabelText("Adónde quieres llegar"));
    await user.type(screen.getByLabelText("Adónde quieres llegar"), "1500");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    expect(backend.callsTo("create_goal")[0]!.args.input).toMatchObject({ free: { direction: "lower-better", start_si: 1800, target_si: 1500 } });
  });

  it("leaves nothing folded from a kind of goal that was not chosen in the end", async () => {
    const { user, backend } = setup({ create_goal: () => sprintDetail() });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    await user.click(screen.getByText("Fecha, prioridad e hitos (opcional)"));
    await user.type(screen.getByLabelText(/^Hitos/), "10; 20");
    await user.click(screen.getByRole("radio", { name: "Una marca de la app" }));
    await user.click(screen.getByRole("button", { name: "Objetivo de fuerza de prensión" }));
    await user.type(screen.getByLabelText(/Valor objetivo/), "50");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    expect(backend.callsTo("create_goal")[0]!.args.input).toMatchObject({ milestones: [], due_date: null });
  });

  it("performance templates share the dashboard target and grip asks for the side", async () => {
    const { user, backend } = setup({ create_goal: () => sprintDetail() });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    await user.click(screen.getByRole("radio", { name: "Una marca de la app" }));
    expect(within(screen.getByRole("list", { name: "Plantillas de rendimiento" })).getAllByRole("button")).toHaveLength(GOAL_CATALOG.performance_templates.length);
    await user.click(screen.getByRole("button", { name: "Objetivo de fuerza de prensión" }));
    await user.selectOptions(screen.getByLabelText("Lado"), "left");
    await user.type(screen.getByLabelText(/Valor objetivo/), "50");
    expect(screen.getByText(/mismo objetivo que ves en Mi cuerpo/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    expect(backend.callsTo("create_goal")[0]!.args.input).toMatchObject({
      kind: "performance",
      target_ref: { kind: "assessment", ref_id: "grip-strength", side: "left" },
      target_value_si: 50,
    });
  });

  it("asks for the side in every template measured by side, and only in those", async () => {
    const { user, backend } = setup({ create_goal: () => sprintDetail() });
    await user.click(await screen.findByRole("button", { name: "Crear uno a mi medida" }));
    await user.click(screen.getByRole("radio", { name: "Una marca de la app" }));
    for (const t of GOAL_CATALOG.performance_templates) {
      await user.click(screen.getByRole("button", { name: t.name.es }));
      expect(!!screen.queryByLabelText("Lado"), t.id).toBe(t.options[0]!.per_side ?? false);
    }
    await user.click(screen.getByRole("button", { name: GOAL_CATALOG.performance_templates.find((t) => t.id === "side-plank")!.name.es }));
    await user.selectOptions(screen.getByLabelText("Lado"), "left");
    await user.type(screen.getByLabelText(/Valor objetivo/), "60");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await waitFor(() => expect(backend.callsTo("create_goal")).toHaveLength(1));
    expect(backend.callsTo("create_goal")[0]!.args.input).toMatchObject({ target_ref: { ref_id: "side-plank", side: "left" } });
  });

  it("shows the phases, opens the current one and marks a stage", async () => {
    const { user, backend } = setup({ set_stage_reached: () => lsitDetail(4) });
    const art = await openLsit(user);
    const ladder = within(art).getByRole("region", { name: "Progresión" });
    const items = within(ladder)
      .getAllByRole("listitem")
      .filter((li) => li.classList.contains("phase"));
    expect(items).toHaveLength(6);
    expect(items[2]).toHaveAttribute("data-state", "reached");
    expect(items[3]).toHaveAttribute("data-state", "current");
    expect(within(items[3]!).getByRole("button", { name: /Fase 4: L-sit completo/ })).toHaveAttribute("aria-expanded", "true");
    expect(within(items[4]!).getByRole("button", { name: /Fase 5/ })).toHaveAttribute("aria-expanded", "false");
    expect(within(ladder).getByText("Progresión orientativa, sin fuente verificada")).toBeInTheDocument();
    await user.click(within(ladder).getByRole("button", { name: "Marcar como lograda L-sit completo" }));
    await waitFor(() => expect(backend.callsTo("set_stage_reached")[0]!.args).toMatchObject({ goalId: 1, stageId: 103, reached: true }));
  });

  it("records an attempt and explains an unmet criterion", async () => {
    const { user, backend } = setup({
      record_goal_attempt: () => ({ attempt_id: 8, outcome: { reaches_stage: false, unmet: { kind: "seconds", achieved: 7, required: 10 } }, detail: lsitDetail(3) }),
    });
    const art = await openLsit(user);
    await user.click(within(art).getByRole("button", { name: "Registrar intento" }));
    const form = screen.getByRole("form", { name: "Registrar intento" });
    await user.selectOptions(within(form).getByLabelText("Etapa"), "104");
    await user.type(within(form).getByLabelText("Duración (s)"), "7");
    await user.type(within(form).getByLabelText("Notas"), "cadera baja");
    await user.click(within(form).getByRole("button", { name: "Guardar intento" }));
    await waitFor(() => expect(backend.callsTo("record_goal_attempt")).toHaveLength(1));
    expect(backend.callsTo("record_goal_attempt")[0]!.args.input).toMatchObject({ goal_id: 1, stage_id: 104, success: true, duration_s: 7, notes: "cadera baja", performed_on: TODAY });
    expect(await screen.findByText(/La etapa sigue pendiente: 7 s de 10 s/)).toBeInTheDocument();
  });

  it("shows attempts with local media, missing files and deletion with confirmation", async () => {
    const after: GoalDetail = { ...lsitDetail(3), attempts: [] };
    const { user, backend } = setup({ attach_goal_media: () => null, delete_goal_attempt: () => after });
    const art = await openLsit(user);
    const attempts = within(art).getByRole("region", { name: "Intentos" });
    expect(within(attempts).getByLabelText("Vídeo del intento")).toHaveAttribute("src", `${MEDIA_BASE}31`);
    expect(within(attempts).getByText("Archivo no disponible")).toBeInTheDocument();
    expect(within(attempts).getByText("codos bloqueados")).toBeInTheDocument();
    expect(within(attempts).getByText(/puede contener metadatos como la ubicación/)).toBeInTheDocument();
    await user.click(within(attempts).getByRole("button", { name: "Añadir foto o vídeo" }));
    await waitFor(() => expect(backend.callsTo("attach_goal_media")[0]!.args).toEqual({ attemptId: 7 }));
    await user.click(within(attempts).getByRole("button", { name: "Borrar intento" }));
    expect(backend.callsTo("delete_goal_attempt")).toHaveLength(0);
    await user.click(within(attempts).getByRole("button", { name: "Sí, borrar" }));
    await waitFor(() => expect(backend.callsTo("delete_goal_attempt")[0]!.args).toMatchObject({ attemptId: 7 }));
    expect(await within(art).findByText("Todavía no hay intentos.")).toBeInTheDocument();
  });

  it("completes a goal when proposed and keeps it read-only until reopened", async () => {
    const done: GoalDetail = lsitDetail(6);
    done.summary = { ...done.summary, suggest_complete: false, goal: { ...done.summary.goal, status: "completed", completed_at: "2026-12-10T12:00:00Z" } };
    const { user, backend } = setup({ get_goal: () => lsitDetail(6), set_goal_status: () => done });
    const art = await openLsit(user);
    expect(within(art).getByText(/Has logrado la última etapa/)).toBeInTheDocument();
    await user.click(within(art).getByRole("button", { name: "Marcar como completado" }));
    await waitFor(() => expect(backend.callsTo("set_goal_status")[0]!.args).toMatchObject({ goalId: 1, status: "completed" }));
    expect(await within(art).findByRole("button", { name: "Reabrir" })).toBeInTheDocument();
    expect(within(art).queryByRole("button", { name: "Registrar intento" })).not.toBeInTheDocument();
    expect(within(art).getAllByRole("listitem").length).toBeGreaterThan(6);
  });

  it("performance goal: practice note, record-result link, shared target history and milestones", async () => {
    const onRecord = vi.fn();
    const { user } = setup({}, onRecord);
    await user.click(await screen.findByRole("button", { name: /Abrir 10 m/ }));
    const art = await screen.findByRole("article", { name: "10 m en 1,80 s" });
    expect(within(art).getByText("Resultado actual").nextSibling).toHaveTextContent("1,86 s");
    const history = within(art).getByRole("region", { name: "Historial" });
    expect(history).toHaveTextContent("Meta cambiada: 1,85 s → 1,8 s");
    expect(history).toHaveTextContent("Hito alcanzado: 1,9 s");
    await user.click(within(art).getByRole("button", { name: "Registrar intento" }));
    expect(screen.getByText(/Práctica, no cuenta para el objetivo/)).toBeInTheDocument();
    await user.click(within(art).getAllByRole("button", { name: "Registrar resultado" })[0]!);
    expect(onRecord).toHaveBeenCalledWith({ kind: "assessment", ref_id: "sprint-10m", side: "none" });
  });

  it("shows the stop guideline before recording a demanding skill", async () => {
    const d = lsitDetail(1, { demanding: true });
    d.stop_text = "Detén el intento ante dolor, mareo, dolor u opresión en el pecho, falta de aire desproporcionada, palpitaciones o cualquier síntoma inusual, y no lo repitas ese día.";
    const { user } = setup({ get_goal: () => d });
    const art = await openLsit(user);
    await user.click(within(art).getByRole("button", { name: "Registrar intento" }));
    const form = screen.getByRole("form", { name: "Registrar intento" });
    expect(within(form).getByRole("note")).toHaveTextContent(/Detén el intento.*sin referencia verificada/);
  });

  it("shows the pain advice with referral before recording any other attempt", async () => {
    const { user } = setup({ get_goal: () => lsitDetail(1) });
    const art = await openLsit(user);
    await user.click(within(art).getByRole("button", { name: "Registrar intento" }));
    const form = screen.getByRole("form", { name: "Registrar intento" });
    expect(within(form).getByRole("note")).toHaveTextContent(/para\. Si persiste, consulta a un profesional sanitario/);
  });
});

describe("Stopwatch", () => {
  it("hands the stopped time in tenths of a second", async () => {
    const user = userEvent.setup();
    const now = vi.spyOn(Date, "now").mockReturnValue(1_000);
    const onStop = vi.fn();
    render(<Stopwatch onStop={onStop} />);
    await user.click(screen.getByRole("button", { name: "Iniciar" }));
    now.mockReturnValue(15_340);
    await user.click(screen.getByRole("button", { name: "Parar" }));
    expect(onStop).toHaveBeenCalledWith(14.3);
    expect(screen.getByRole("group", { name: "Cronómetro" })).toHaveTextContent("14,3 s");
    now.mockRestore();
  });
});
