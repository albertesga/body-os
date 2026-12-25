import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { Today } from "../../ipc/bindings/learn/Today";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { mockFoodState, type FoodOptions } from "../../test/foodFixtures";
import { GOAL_CATALOG } from "../../test/goalsFixtures";
import { LEARN_NEEDS_SETUP, mockLearnState, type LearnOptions } from "../../test/learnFixtures";
import { mockPlanState } from "../../test/planFixtures";
import { view as recs } from "../../test/recommendations";
import { mockWeekState } from "../../test/weekFixtures";
import { mockWorkoutState } from "../../test/workoutFixtures";
import { TodayScreen } from "./TodayScreen";

const TODAY = "2026-12-10";
const MEALS: FoodOptions["meals"] = [[TODAY, 0, "overnight-oats-kiwi", "completed"], [TODAY, 1, "salmon-teriyaki-plate", "completed"], [TODAY, 2, "chickpea-cod-stew"]];
const EATEN = MEALS!.map(([date, slot, id]) => [date, slot, id, "completed"] as const) as unknown as FoodOptions["meals"];

/** Thursday 10; session B at 18:30 unless it is already done. */
function setup(o: LearnOptions & { at?: [number, number]; meals?: FoodOptions["meals"]; trained?: boolean; handlers?: Parameters<typeof mockBackend>[1] } = {}) {
  const plan = mockPlanState({ withPlan: true, today: TODAY });
  const entry = plan.state.entries.find((e) => e.date === TODAY)!;
  if (o.trained) entry.status = "completed";
  const food = mockFoodState({ meals: o.meals ?? MEALS });
  const learn = mockLearnState(o);
  const week = mockWeekState(plan, [{ date: TODAY, start_min: 1110, duration_min: 60, theme_id: 1, title: null, calendar_entry_id: entry.id }], food, learn);
  const backend = mockBackend({ profile: PROFILE }, {
    ...mockWorkoutState({}).handlers, ...plan.handlers, ...week.handlers, ...food.handlers, ...learn.handlers, list_goals: () => [], get_goal_catalog: () => GOAL_CATALOG, get_recommendations: () => recs([]), ...o.handlers,
  });
  const on = { onStarted: vi.fn(), onContinue: vi.fn(), onOpenPlan: vi.fn(), onOpenGoals: vi.fn(), onOpenProgress: vi.fn(), onOpenAdvice: vi.fn(), onCook: vi.fn(), onStudy: vi.fn(), onOpenNutrition: vi.fn(), onSetUpFood: vi.fn(), onSetUpLearn: vi.fn(), onOpenCredits: vi.fn() };
  const screenOf = (today: string) => <TodayScreen today={today} active={null} now={() => new Date(2026, 11, 10, ...(o.at ?? [18, 50]))} {...on} />;
  const { rerender } = render(screenOf(TODAY));
  return { user: userEvent.setup(), learn, plan, backend, on, turnTo: (today: string) => rerender(screenOf(today)) };
}
const title = () => screen.findByRole("heading", { level: 1 });
const line = async () => within(await screen.findByRole("list", { name: "Tu día" }));
const ENGLISH: LearnOptions["blocks"] = [{ date: TODAY, domain_id: "english", start_min: 1140, duration_min: 12 }];

describe("Today with study", () => {
  it("after the workout, the study of 19:00 is next", async () => {
    const { user, on, learn } = setup({ blocks: ENGLISH, trained: true });
    expect(await title()).toHaveTextContent("A las 19:00, Inglés");
    expect(screen.getByRole("region", { name: "Estudio de hoy" })).toHaveTextContent("Supervivencia: saludar, pedir y no entender, 4 repasos y 4 tarjetas nuevas");
    await user.click(screen.getByRole("button", { name: "5 min" }));
    await user.click(screen.getByRole("button", { name: "Estudiar" }));
    expect(on.onStudy).toHaveBeenCalledWith({ kind: "session", domainId: "english", minutes: 5, blockId: learn.state.blocks[0]!.id });
  });

  it("puts the day in order: meals, workout, study and dinner", async () => {
    setup({ blocks: ENGLISH });
    expect((await line()).getAllByRole("listitem").map((li) => li.querySelector("b")!.textContent)).toEqual([
      "✓ 08:30 Desayuno, ya comida", "✓ 14:00 Comida, ya comida", "18:30 Sesión B", "19:00 Inglés", "21:00 Cena",
    ]);
    // The session, still to do, goes first.
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
  });

  it("with everything else done, offers what Aprender proposes", async () => {
    const { user, on } = setup({ trained: true, meals: EATEN });
    expect(await title()).toHaveTextContent(/^Te toca /);
    await user.click(screen.getByRole("button", { name: "Estudiar" }));
    expect(on.onStudy).toHaveBeenCalledWith(expect.objectContaining({ kind: "session", minutes: 12, blockId: undefined }));
  });

  it("lets the user prefer another domain and a shorter session", async () => {
    const { user, on } = setup({ trained: true, meals: EATEN });
    await title();
    await user.click(within(screen.getByRole("group", { name: "Qué estudiar" })).getByRole("button", { name: "Humor" }));
    expect(await title()).toHaveTextContent("Te toca Humor");
    await user.click(screen.getByRole("button", { name: "5 min" }));
    await user.click(screen.getByRole("button", { name: "Estudiar" }));
    expect(on.onStudy).toHaveBeenCalledWith(expect.objectContaining({ domainId: "humor", minutes: 5 }));
  });

  it("a planned length is one more option, up to an hour", async () => {
    const english = mockLearnState().handlers.learn_get_today!({}) as { plan: Today };
    const domains = english.plan.domains.map((d) => (d.domainId === "english" ? { ...d, sizes: [...d.sizes, { ...d.sizes[0]!, minutes: 60, reviews: 9, newCards: 1 }] } : d));
    const { user, on } = setup({ blocks: [{ ...ENGLISH![0]!, duration_min: 90 }], trained: true, plan: { domains } });
    await title();
    expect(screen.getByRole("button", { name: "60 min" })).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByRole("region", { name: "Estudio de hoy" })).toHaveTextContent("9 repasos y 1 tarjeta nueva");
    expect(screen.queryByRole("group", { name: "Qué estudiar" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Estudiar" }));
    expect(on.onStudy).toHaveBeenCalledWith(expect.objectContaining({ domainId: "english", minutes: 60 }));
  });

  it("on a day without study it is one more option, not what comes next", async () => {
    const { user } = setup({ trained: true, meals: EATEN, plan: { status: "rest" } });
    expect(await title()).toHaveTextContent("Sesión B, hecha");
    await user.click(within(await screen.findByRole("region", { name: "Estudio" })).getByRole("button", { name: "Ver la sesión" }));
    expect(await title()).toHaveTextContent(/^Te toca /);
    await waitFor(async () => expect(await title()).toHaveFocus());
  });

  it("marks it as done and what comes next takes its place", async () => {
    const { user, learn } = setup({ blocks: ENGLISH, trained: true });
    await user.click(await screen.findByRole("button", { name: "Ya está hecha" }));
    await waitFor(async () => expect(await title()).toHaveTextContent(/^A las 21:00/));
    expect(learn.state.blocks[0]!.status).toBe("done");
    await user.click((await line()).getByRole("button", { name: /Inglés/ }));
    expect(await title()).toHaveTextContent("Hecha: Inglés");
    await user.click(screen.getByRole("button", { name: "Volver a dejarla pendiente" }));
    await waitFor(() => expect(learn.state.blocks[0]!.status).toBe("pending"));
  });

  it("says nothing of study until Aprender is set up", async () => {
    const { backend } = setup({ state: LEARN_NEEDS_SETUP });
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect(screen.queryByRole("region", { name: "Estudio" })).not.toBeInTheDocument();
    expect(backend.callsTo("learn_get_today")).toHaveLength(0);
  });

  it("asks for the study of the new day after midnight", async () => {
    let day = 10;
    const learn = mockLearnState();
    const today = learn.handlers.learn_get_today!({}) as { blocks: object[] };
    const block = (title: string) => ({ ...mockLearnState({ blocks: ENGLISH }).state.blocks[0]!, title });
    const { turnTo } = setup({ blocks: ENGLISH, handlers: { learn_get_today: () => ({ ...today, blocks: [block(day === 10 ? "Inglés" : "Lo del viernes")] }) } });
    expect((await line()).getByText(/Inglés/)).toBeInTheDocument();
    day = 11;
    turnTo("2026-12-11");
    await waitFor(async () => expect((await line()).getByText(/Lo del viernes/)).toBeInTheDocument());
    expect((await line()).queryByText(/Inglés/)).not.toBeInTheDocument();
  });

  it("keeps the rest of the day when the study cannot be read", async () => {
    setup({ state: { ...LEARN_NEEDS_SETUP, status: "unavailable", message: "No se han podido abrir los datos de Aprender." } });
    expect(await screen.findByRole("alert")).toHaveTextContent("Falta tu estudio");
    expect(await title()).toHaveTextContent("Hoy toca la sesión B");
    expect((await line()).getAllByRole("listitem")).toHaveLength(4);
  });
});
