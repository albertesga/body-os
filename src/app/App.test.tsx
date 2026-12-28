import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { FullCopies } from "../ipc/bindings/FullCopies";
import { COPIES, copiesHandlers } from "../test/copiesFixtures";
import { dashboard } from "../test/dashboardFixtures";
import { mockBackend, PROFILE } from "../test/fixtures";
import { mockFoodState } from "../test/foodFixtures";
import { GOAL_CATALOG, lsitSummary } from "../test/goalsFixtures";
import { mockLearnState } from "../test/learnFixtures";
import { mockPadelState } from "../test/padelFixtures";
import { mockPlanState } from "../test/planFixtures";
import { mockWeekState } from "../test/weekFixtures";
import { view } from "../test/recommendations";
import { mockWorkoutState } from "../test/workoutFixtures";
import { App } from "./App";

const TODAY = "2026-12-10";
const nav = () => screen.getByRole("navigation", { name: "Principal" });

/** The whole app with an in-memory backend: a plan with a session today. */
function setup(o: { active?: boolean; withPlan?: boolean; profile?: typeof PROFILE | null; handlers?: Parameters<typeof mockBackend>[1] } = {}) {
  const workout = mockWorkoutState({ active: o.active });
  const plan = mockPlanState({ withPlan: o.withPlan ?? true, today: TODAY });
  const week = mockWeekState(plan);
  const backend = mockBackend({ profile: o.profile === undefined ? PROFILE : o.profile }, {
    ...workout.handlers,
    ...plan.handlers,
    ...week.handlers,
    ...mockPadelState(plan, week, "2026-12-10").handlers,
    get_dashboard: () => dashboard(),
    list_goals: () => [lsitSummary(3)],
    get_goal_catalog: () => GOAL_CATALOG,
    list_reports: () => [],
    get_assessment_library: () => ({ catalog: { version: 1, metrics: [], sources: [] }, custom: [], stop_text: "", referral_text: "" }),
    get_readiness_check: () => null,
    get_recommendations: () => view([]),
    get_recommendation_feedback: () => ({ decisions: [], total: 0, page: 0, usefulness: [], restorable: [] }),
    ...o.handlers,
  });
  render(<App today={TODAY} />);
  return { user: userEvent.setup(), backend, workout, plan };
}
const today = () => screen.findByRole("heading", { level: 1, name: /Hoy toca la sesión B/ });

describe("App", () => {
  it("shows the onboarding when there is no profile", async () => {
    setup({ profile: null, withPlan: false });
    expect(await screen.findByRole("heading", { name: "¿Quién eres?" })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "Principal" })).not.toBeInTheDocument();
  });

  it("opens on today's session once the profile exists", async () => {
    setup();
    expect(await today()).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: "Hoy" })).toHaveAttribute("aria-current", "page");
  });

  it("goes from the onboarding to today with the plan already made", async () => {
    const { user, plan } = setup({ profile: null, withPlan: false });
    await screen.findByRole("heading", { name: "¿Quién eres?" });
    await user.type(screen.getByLabelText("Nombre"), "Alex");
    await user.type(screen.getByLabelText("Edad"), "34");
    await user.type(screen.getByLabelText("Altura"), "178");
    await user.type(screen.getByLabelText("Peso"), "74");
    await user.click(screen.getByRole("button", { name: /Principiante/ }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Sin material" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Movilidad" }));
    await user.click(screen.getByRole("button", { name: "Siguiente" }));
    await user.click(screen.getByRole("button", { name: "Jueves" }));
    await user.click(screen.getByRole("button", { name: "Crear mi plan" }));
    expect(await today()).toBeInTheDocument();
    expect(plan.state.routines).toHaveLength(2);
  });

  describe("when it cannot open its data", () => {
    const broken = (message: string, info: FullCopies) => ({
      ...copiesHandlers(info),
      get_user_profile: () => {
        throw { kind: "unavailable", field: null, message };
      },
    });

    it("explains it, and offers nothing that would not help", async () => {
      setup({ handlers: broken("Actualiza Plan OS para abrirla; no se ha modificado nada.", { ...COPIES, can_restore: false }) });
      expect(await screen.findByRole("heading", { name: "No se puede abrir Plan OS" })).toBeInTheDocument();
      expect(screen.getByRole("alert")).toHaveTextContent("Actualiza Plan OS");
      await act(async () => {});
      expect(screen.queryByRole("button")).not.toBeInTheDocument();
    });

    it("goes back to a copy, and the app closes and opens again", async () => {
      const { user, backend } = setup({ handlers: { ...broken("No se ha podido abrir la base de datos local.", { ...COPIES, closed: ["body"] }), restore_full_copy: () => ({ restarting: true }) } });
      expect(await screen.findByText(/no se borran: se quedan en la carpeta de la app con otro nombre/)).toBeInTheDocument();
      await user.click(screen.getAllByRole("button", { name: /^Restaurar la del/ })[0]!);
      await user.type(await screen.findByLabelText("Escribe RESTAURAR para confirmarlo"), "RESTAURAR");
      await user.click(screen.getByRole("button", { name: "Restaurar" }));
      expect(await screen.findByText(/se cierra y se vuelve a abrir solo/)).toBeInTheDocument();
      expect(backend.callsTo("restore_full_copy")).toHaveLength(1);
    });
  });

  it("starts again with the data of a copy", async () => {
    const { user, backend } = setup({ handlers: copiesHandlers() });
    await today();
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    await user.click(await screen.findByRole("button", { name: "Copias" }));
    await user.click(await screen.findByRole("button", { name: "Elegir una copia" }));
    await user.type(await screen.findByLabelText("Escribe RESTAURAR para confirmarlo"), "RESTAURAR");
    const before = backend.callsTo("get_user_profile").length;
    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    expect(await today()).toBeInTheDocument();
    expect(backend.callsTo("get_user_profile").length).toBeGreaterThan(before);
    expect(screen.getByText(/^Copia restaurada\./)).toBeInTheDocument();
  });

  it("brings a copy to a new computer without going through the setup", async () => {
    let restored = false;
    const { user } = setup({
      profile: null,
      handlers: {
        ...copiesHandlers({ ...COPIES, copies: [], media: { files: 0, bytes: 0 } }),
        get_user_profile: () => (restored ? PROFILE : null),
        restore_full_copy: () => {
          restored = true;
          return { restarting: false };
        },
      },
    });
    await user.click(await screen.findByRole("button", { name: "Tengo una copia de Plan OS" }));
    await user.click(await screen.findByRole("button", { name: "Atrás" }));
    expect(await screen.findByRole("heading", { name: "¿Quién eres?" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Tengo una copia de Plan OS" }));
    await user.click(await screen.findByRole("button", { name: "Elegir una copia" }));
    await user.type(await screen.findByLabelText("Escribe RESTAURAR para confirmarlo"), "RESTAURAR");
    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    expect(await today()).toBeInTheDocument();
  });

  it("shows what is shared first, then each module, and Settings, and marks the current one", async () => {
    const { user } = setup();
    await today();
    expect(within(nav()).getAllByRole("button").map((b) => b.textContent)).toEqual(["Hoy", "Semana", "Plan", "Ejercicios", "Objetivos", "Progreso", "Partidos", "Recetas", "Compra", "Nutrición", "Camino", "Practicar", "Biblioteca", "Avance"]);
    const body = within(nav()).getByRole("group", { name: "Cuerpo" });
    expect(within(body).getAllByRole("button").map((b) => b.textContent)).toEqual(["Plan", "Ejercicios", "Objetivos", "Progreso", "Partidos"]);
    const food = within(nav()).getByRole("group", { name: "Comida" });
    expect(within(food).getAllByRole("button").map((b) => b.textContent)).toEqual(["Recetas", "Compra", "Nutrición"]);
    const learn = within(nav()).getByRole("group", { name: "Aprender" });
    expect(within(learn).getAllByRole("button").map((b) => b.textContent)).toEqual(["Camino", "Practicar", "Biblioteca", "Avance"]);
    // Shortcuts are for the first nine.
    expect(within(nav()).getByRole("button", { name: "Nutrición" })).toHaveAttribute("title", "Nutrición (⌘9)");
    expect(within(learn).getByRole("button", { name: "Camino" })).toHaveAttribute("title", "Camino");
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    expect(screen.getByRole("button", { name: "Ajustes" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByLabelText("Nombre")).toHaveValue("Alex");
  });

  it("opens destinations with Cmd or Ctrl and a number, but not while typing", async () => {
    const { user } = setup();
    await today();
    await user.keyboard("{Meta>}0{/Meta}");
    expect(within(nav()).getByRole("button", { name: "Hoy" })).toHaveAttribute("aria-current", "page");
    await user.keyboard("{Meta>}6{/Meta}");
    expect(await screen.findByRole("heading", { level: 1, name: "Tu progreso" })).toBeInTheDocument();
    await user.keyboard("{Control>}4{/Control}");
    expect(await screen.findByRole("heading", { level: 1, name: "Ejercicios" })).toBeInTheDocument();
    await user.click(screen.getByLabelText("Buscar"));
    await user.keyboard("{Control>}1{/Control}");
    expect(screen.getByRole("heading", { level: 1, name: "Ejercicios" })).toBeInTheDocument();
    (document.activeElement as HTMLElement).blur();
    await user.keyboard("{Control>}2{/Control}");
    expect(await screen.findByRole("heading", { level: 1, name: /^Semana del/ })).toBeInTheDocument();
    await user.keyboard("{Control>}9{/Control}");
    expect(within(nav()).getByRole("button", { name: "Nutrición" })).toHaveAttribute("aria-current", "page");
  });

  it("starts today's session full screen, and coming back offers to continue it", async () => {
    const { user, workout } = setup();
    await today();
    await user.click(screen.getByRole("button", { name: "Empezar" }));
    expect(await screen.findByRole("dialog", { name: /Press de banca con barra/ })).toBeInTheDocument();
    expect(screen.queryByRole("navigation", { name: "Principal" })).not.toBeInTheDocument();
    await user.type(screen.getByLabelText("kg"), "50");
    await user.click(screen.getByRole("button", { name: "Serie hecha" }));
    await waitFor(() => expect(workout.state.session!.exercises[0]!.sets[0]!.completed_at).not.toBeNull());
    await user.click(screen.getByRole("button", { name: "Salir y seguir más tarde" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Sigue con la sesión A" })).toBeInTheDocument();
    // From any other destination the open session is still one click away.
    await user.click(within(nav()).getByRole("button", { name: "Objetivos" }));
    await user.click(await screen.findByRole("button", { name: "Continuar" }));
    expect(await screen.findByRole("dialog", { name: /Descanso|Press de banca/ })).toBeInTheDocument();
  });

  it("reaches every former screen from Progress and Settings, with one main heading each", async () => {
    const { user } = setup();
    await today();
    const oneTitle = async (where: string) => {
      await waitFor(() => expect(screen.getAllByRole("heading", { level: 1 }).length, where).toBeGreaterThan(0));
      expect(screen.getAllByRole("heading", { level: 1 }), where).toHaveLength(1);
    };
    for (const name of ["Semana", "Plan", "Ejercicios", "Objetivos", "Partidos", "Progreso"]) {
      await user.click(within(nav()).getByRole("button", { name }));
      await oneTitle(name);
    }
    for (const name of ["Mi cuerpo", "Historial", "Medirte", "Informes", "Consejos"]) {
      await user.click(await screen.findByRole("button", { name }));
      await oneTitle(name);
      await user.click(screen.getByRole("button", { name: "‹ Progreso" }));
    }
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    await oneTitle("Ajustes");
    await user.click(screen.getByRole("button", { name: "Importar datos" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Importar datos" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "‹ Ajustes" }));
    expect(screen.getByLabelText("Nombre")).toBeInTheDocument();
  });

  it("goes from a muscle of the map to its exercises and back to the map", async () => {
    const { user } = setup();
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Progreso" }));
    await user.click(await screen.findByRole("button", { name: "Mi cuerpo" }));
    const map = await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
    await user.click(within(map).getByRole("checkbox", { name: /Cuádriceps/ }));
    await user.click(await screen.findByRole("button", { name: "Ver ejercicios" }));
    expect(await screen.findByLabelText("Músculo")).toHaveValue("quadriceps");
    await user.click(await screen.findByRole("button", { name: /^Sentadilla trasera con barra/ }));
    await user.click(await screen.findByRole("button", { name: "Ver en el mapa" }));
    const again = await screen.findByRole("group", { name: /Mapa corporal, vista anterior/ });
    await waitFor(() => expect(within(again).getByRole("checkbox", { name: /Cuádriceps/ })).toHaveAttribute("data-part", "primary"));
  });

  it("opens the credits from the image of an exercise", async () => {
    const { user } = setup();
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Ejercicios" }));
    await user.click(await screen.findByRole("button", { name: /^Press de banca con barra/ }));
    await user.click(await screen.findByRole("button", { name: "Créditos" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Ajustes" })).toBeInTheDocument();
    expect(await screen.findByRole("heading", { name: "Everkinetic open data" })).toBeInTheDocument();
  });

  it("shows the training settings inside Settings", async () => {
    const { user } = setup();
    await today();
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    await user.click(screen.getByRole("button", { name: "Entrenamiento" }));
    expect(await screen.findByRole("group", { name: "Unidad de peso" })).toBeInTheDocument();
  });

  it("an empty history leads to today's session", async () => {
    const { user } = setup();
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Progreso" }));
    await user.click(await screen.findByRole("button", { name: "Historial" }));
    await user.click(await screen.findByRole("button", { name: "Ir a la sesión de hoy" }));
    expect(await today()).toBeInTheDocument();
  });

  it("cooks the next meal full screen and comes back to today with it recorded", async () => {
    const food = mockFoodState({ meals: [[TODAY, 2, "salmon-teriyaki-plate"]] });
    const { user } = setup({ handlers: { ...food.handlers, list_goals: () => [] }, withPlan: false });
    // Late enough to be what comes next at whatever hour the tests run.
    food.state.meals[0]!.start_min = 23 * 60 + 30;
    await user.click(await screen.findByRole("button", { name: "Cocinar" }));
    const kitchen = await screen.findByRole("dialog", { name: /^Cocinar Salmón teriyaki/ });
    await user.click(await within(kitchen).findByRole("button", { name: "Empezar a cocinar" }));
    await user.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}");
    await user.click(within(kitchen).getByRole("button", { name: "Me lo he comido" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(await screen.findByRole("button", { name: /ya comida/ })).toBeInTheDocument();
    expect(food.state.meals[0]!.status).toBe("completed");
  });

  it("leaves the kitchen for the credits of the photo", async () => {
    const food = mockFoodState();
    const { user } = setup({ handlers: food.handlers });
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Recetas" }));
    await user.click(await screen.findByRole("button", { name: /^Salmón teriyaki/ }));
    await user.click(await screen.findByRole("button", { name: "Cocinar" }));
    await user.click(await within(await screen.findByRole("dialog", { name: /^Cocinar/ })).findByRole("button", { name: "Créditos" }));
    expect(await screen.findByRole("heading", { name: "Fotos y vídeos de las recetas" })).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("opens the setup of Comida the first time and nothing else changes if it is left", async () => {
    const { user, backend } = setup();
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Recetas" }));
    expect(await screen.findByRole("heading", { level: 1, name: "¿Qué quieres conseguir?" })).toBeInTheDocument();
    await user.click(within(nav()).getByRole("button", { name: "Hoy" }));
    expect(await today()).toBeInTheDocument();
    expect(backend.callsTo("complete_food_setup")).toHaveLength(0);
  });

  it("changes the answers of Comida from Settings", async () => {
    const { user } = setup({ handlers: mockFoodState().handlers });
    await screen.findByRole("navigation", { name: "Principal" });
    await user.click(screen.getByRole("button", { name: "Ajustes" }));
    await user.click(await screen.findByRole("button", { name: "Comida" }));
    expect(await screen.findByRole("form", { name: "Comida" })).toBeInTheDocument();
  });

  it("studies full screen from the path and comes back to it with the topic read again", async () => {
    const learn = mockLearnState();
    const { user, backend } = setup({ handlers: learn.handlers });
    await screen.findByRole("navigation", { name: "Principal" });
    await user.click(within(nav()).getByRole("button", { name: "Camino" }));
    await user.click(within(await screen.findByRole("region", { name: "Siguiente tema" })).getByRole("button", { name: "Estudiar" }));
    const session = await screen.findByRole("dialog");
    await waitFor(() => expect(backend.callsTo("learn_start_session")).toHaveLength(1));
    const reads = backend.callsTo("learn_get_path").length;
    await user.click(await within(session).findByRole("button", { name: "Salir de la sesión" }));
    await user.click(await screen.findByRole("button", { name: "Salir" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
    expect(screen.getByRole("heading", { level: 1, name: "Camino" })).toBeInTheDocument();
    await waitFor(() => expect(backend.callsTo("learn_get_path").length).toBeGreaterThan(reads));
  });

  it("goes from a topic to one of its cards and back", async () => {
    const learn = mockLearnState();
    const { user } = setup({ handlers: learn.handlers });
    await screen.findByRole("navigation", { name: "Principal" });
    await user.click(within(nav()).getByRole("button", { name: "Camino" }));
    await user.click(await screen.findByRole("button", { name: /^Historia/ }));
    const { title, cards } = learn.state.topics.find((t) => t.key === "hi-01-01")!;
    await user.click(screen.getByRole("button", { name: (name) => name.includes(title.split(" · ").at(-1)!) }));
    const topic = await screen.findByRole("dialog", { name: /Prehistoria/ });
    const card = cards.find((c) => c.title === "Cueva de Altamira")!.title;
    await user.click(within(topic).getByRole("button", { name: new RegExp(`^${card}`) }));
    expect(await screen.findByRole("dialog", { name: card })).toBeInTheDocument();
    await user.keyboard("{Escape}");
    expect(await screen.findByRole("dialog", { name: /Prehistoria/ })).toBeInTheDocument();
  });

  it("opens the setup of Aprender the first time and nothing else changes if it is left", async () => {
    const { user, backend } = setup();
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Camino" }));
    expect(await screen.findByRole("button", { name: "Inglés" })).toBeInTheDocument();
    await user.click(within(nav()).getByRole("button", { name: "Hoy" }));
    expect(await today()).toBeInTheDocument();
    expect(backend.callsTo("learn_complete_setup")).toHaveLength(0);
  });

  it("writes something down from any screen, also while typing, without leaving it", async () => {
    const learn = mockLearnState();
    const { user } = setup({ handlers: learn.handlers });
    await user.click(await screen.findByRole("button", { name: "Semana" }));
    const week = await screen.findByRole("heading", { level: 1 });
    await user.click(screen.getByRole("button", { name: "Nueva isla" }));
    const name = await screen.findByRole("textbox", { name: "Nombre" });
    await user.type(name, "Guitarra");
    await user.keyboard("{Control>}j{/Control}");
    expect(await screen.findByRole("textbox", { name: "Qué quieres recordar" })).toHaveFocus();
    const before = learn.tools.notes.length;
    await user.keyboard("break the ice{Control>}{Enter}{/Control}");
    expect(await screen.findByText("Guardado en Por ordenar")).toBeInTheDocument();
    expect(learn.tools.notes).toHaveLength(before + 1);
    // What was being done below is as it was.
    expect(week).toBeInTheDocument();
    expect(screen.getByRole("textbox", { name: "Nombre" })).toHaveValue("Guitarra");
  });

  it("just installed, leads from Today to setting up Comida and Aprender", async () => {
    const { user } = setup({ withPlan: false });
    await user.click(await screen.findByRole("button", { name: "Empezar con Comida" }));
    expect(within(nav()).getByRole("button", { name: "Recetas" })).toHaveAttribute("aria-current", "page");
    await user.click(within(nav()).getByRole("button", { name: "Hoy" }));
    await user.click(await screen.findByRole("button", { name: "Empezar con Aprender" }));
    expect(within(nav()).getByRole("button", { name: "Camino" })).toHaveAttribute("aria-current", "page");
  });

  it("keeps the menu when a screen fails, and lets the user try again or leave", async () => {
    // React reports the error it catches in the console.
    const console_ = vi.spyOn(console, "error").mockImplementation(() => {});
    let broken = true;
    const { user } = setup({ handlers: { get_dashboard: () => (broken ? {} : dashboard()) } });
    await today();
    await user.click(within(nav()).getByRole("button", { name: "Progreso" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Esta pantalla ha fallado" })).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/undefined|TypeError/);
    expect(within(nav()).getByRole("button", { name: "Progreso" })).toHaveAttribute("aria-current", "page");
    await user.click(screen.getByRole("button", { name: "Ir a Hoy" }));
    expect(await today()).toBeInTheDocument();
    await user.click(within(nav()).getByRole("button", { name: "Progreso" }));
    await screen.findByRole("heading", { level: 1, name: "Esta pantalla ha fallado" });
    broken = false;
    await user.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(await screen.findByRole("heading", { level: 1, name: "Tu progreso" })).toBeInTheDocument();
    console_.mockRestore();
  });

  it("leads from the notice to what is waiting to be ordered", async () => {
    const learn = mockLearnState();
    const { user } = setup({ handlers: learn.handlers });
    await today();
    await user.keyboard("{Meta>}j{/Meta}");
    await screen.findByRole("textbox", { name: "Qué quieres recordar" });
    await user.keyboard("no worries");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: "Ver" }));
    expect(await screen.findByText("no worries")).toBeInTheDocument();
    expect(within(nav()).getByRole("button", { name: "Biblioteca" })).toHaveAttribute("aria-current", "page");
    // It leads there again after moving to another tab.
    await user.click(screen.getByRole("button", { name: "Tarjetas" }));
    await user.keyboard("{Meta>}j{/Meta}");
    await user.type(await screen.findByRole("textbox", { name: "Qué quieres recordar" }), "so far so good");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: "Ver" }));
    expect(await screen.findByText("so far so good")).toBeInTheDocument();
  });
});
