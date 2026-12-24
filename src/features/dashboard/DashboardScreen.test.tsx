import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { dashboard, musclePerformance } from "../../test/dashboardFixtures";
import { mockBackend } from "../../test/fixtures";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import { DashboardScreen } from "./DashboardScreen";

const TODAY = "2026-12-10";

async function setup(view: DashboardView = dashboard(), extra: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const user = userEvent.setup();
  const backend = mockBackend(
    { selection: ["soleus"] },
    {
      get_dashboard: () => view,
      get_muscle_performance: (a) => musclePerformance(a.muscleId as string),
      ...extra,
    },
  );
  const onCreateMetric = () => backend.calls.push({ cmd: "ui:create-metric", args: {} });
  render(<DashboardScreen today={TODAY} onCreateMetric={onCreateMetric} />);
  await screen.findByRole("heading", { name: /Qué ha cambiado/ });
  return { user, backend };
}

const map = () => screen.getByRole("group", { name: /Mapa corporal/ });
/** The card's own toggle (summary links share the name). */
const cardBtn = (name: RegExp) => screen.getAllByRole("button", { name }).find((b) => b.hasAttribute("aria-expanded") && b.closest("article"))!;

describe("DashboardScreen", () => {
  it("shows the five dimensions with real values and no global score", async () => {
    await setup();
    for (const name of ["Condición muscular", "Condición cardiorrespiratoria", "Velocidad y agilidad", "Movilidad y equilibrio", "Composición corporal"])
      expect(screen.getByRole("heading", { name: new RegExp(name) })).toBeInTheDocument();
    expect(cardBtn(/Sprint 10 m/)).toHaveTextContent("1,93 s");
    expect(document.body.textContent).not.toMatch(/puntuación|score|nota global:\s*\d|\/100/i);
    expect(screen.getByText(/Sin nota global/)).toBeInTheDocument();
  });

  it("asks Rust for the chosen period and for the previous-period comparison", async () => {
    const { user, backend } = await setup();
    expect(backend.callsTo("get_dashboard")[0]!.args).toMatchObject({ period: "three-months", comparePrevious: false, today: TODAY });
    await user.click(screen.getByRole("radio", { name: "1 año" }));
    await user.click(screen.getByRole("checkbox", { name: /Comparar con el periodo anterior/ }));
    await waitFor(() => expect(backend.callsTo("get_dashboard").at(-1)!.args).toMatchObject({ period: "one-year", comparePrevious: true }));
    expect(typeof backend.callsTo("get_dashboard")[0]!.args.utcOffsetMin).toBe("number");
    expect(screen.getByText(/10 sept 2026 – 10 dic 2026/)).toBeInTheDocument();
  });

  it("expands one card at a time with current, previous, change, best, target and its own chart", async () => {
    const { user } = await setup();
    await user.click(cardBtn(/Sprint 10 m/));
    const card = cardBtn(/Sprint 10 m/).closest("article")!;
    const c = within(card);
    expect(c.getByText("Valor actual").nextSibling).toHaveTextContent("1,93 s");
    expect(c.getByText("Valor anterior").nextSibling).toHaveTextContent("1,9 s");
    expect(c.getByText("Cambio").nextSibling).toHaveTextContent("+0,03 s · +2 %");
    expect(c.getByText("Mejor marca").nextSibling).toHaveTextContent("1,9 s");
    expect(c.getByText(/Último cambio: supera el error de medición \(SEM; Fuente de prueba 2000; población del estudio: Población de prueba\)/)).toBeInTheDocument();
    // Comparing periods carries the reliability note too.
    expect(c.getByText("Periodo anterior → actual").nextSibling).toHaveTextContent("1,97 s → 1,93 s (−0,04 s · supera el error de medición");
    expect(c.getByRole("img", { name: /Sprint 10 m: 3 registros/ })).toBeInTheDocument();
    await user.click(cardBtn(/Peso/));
    expect(cardBtn(/Sprint 10 m/)).toHaveAttribute("aria-expanded", "false");
    const weight = within(cardBtn(/Peso/).closest("article")!);
    // Weight has no direction of its own: with a target it says "towards your target".
    expect(cardBtn(/Peso/)).toHaveTextContent("Hacia tu objetivo");
    expect(cardBtn(/Peso/)).not.toHaveTextContent("Ha mejorado");
    expect(weight.getByText("Mejor marca").nextSibling).toHaveTextContent("No aplica (sin sentido de mejora)");
    expect(weight.getByText("Objetivo", { selector: "dt" }).nextSibling).toHaveTextContent("73 kg · 30 mar 2027 · Cerca (80 % del camino)");
    expect(weight.getByTestId("target-line")).toBeInTheDocument();
  });

  it("draws one stored point without a line and says there is no trend", async () => {
    const { user } = await setup();
    await user.click(cardBtn(/Perímetro de cintura/));
    const card = within(cardBtn(/Perímetro de cintura/).closest("article")!);
    expect(card.queryByTestId("series-line")).not.toBeInTheDocument();
    expect(card.getByText("Un solo registro: sin tendencia.")).toBeInTheDocument();
    expect(card.getByText("Cambio").nextSibling).toHaveTextContent("—");
  });

  it("marks training strength as an estimate with a dashed line", async () => {
    const { user } = await setup();
    await user.click(cardBtn(/Press de banca con barra/));
    const card = within(cardBtn(/Press de banca con barra/).closest("article")!);
    expect(card.getAllByText("entrenamiento · estimación").length).toBeGreaterThan(0);
    expect(card.getByTestId("series-line")).toHaveAttribute("stroke-dasharray", "6 5");
    expect(card.getByText(/Solo se compara con el mismo ejercicio/)).toBeInTheDocument();
  });

  it("summary items explain themselves and open their card", async () => {
    const { user } = await setup();
    const improved = screen.getByRole("region", { name: "Qué ha mejorado" });
    expect(within(improved).getByText(/mejor 1RM estimado de los 3 últimos registros 100 kg frente a 92,5 kg/)).toBeInTheDocument();
    const worsened = screen.getByRole("region", { name: "Qué ha empeorado" });
    expect(within(worsened).getByText(/1,9 s → 1,93 s/)).toBeInTheDocument();
    await user.click(within(worsened).getByRole("button", { name: "Sprint 10 m" }));
    expect(cardBtn(/Sprint 10 m/)).toHaveAttribute("aria-expanded", "true");
    await user.click(screen.getByText(/métricas o apartados sin dato/));
    await user.click(within(screen.getByRole("region", { name: "Falta por medir" })).getByRole("button", { name: "VO2max de laboratorio" }));
    expect(cardBtn(/VO2max de laboratorio/)).toHaveAttribute("aria-expanded", "true");
    const near = screen.getByRole("region", { name: "Objetivos cerca" });
    expect(near).toHaveTextContent("80 % del camino");
    expect(screen.getByText(/umbral de la app, sin referencia científica/)).toBeInTheDocument();
  });

  it("starts the dimensions without data folded, saying what is missing, and opens the one that is asked for", async () => {
    const { user } = await setup();
    const cardio = screen.getByRole("region", { name: /cardiorrespiratoria/ });
    expect(cardio).toHaveTextContent("Sin datos: falta por medir");
    expect(within(cardio).queryByRole("button", { name: /VO2max de laboratorio/ })).not.toBeInTheDocument();
    expect(cardBtn(/Sprint 10 m/)).toBeInTheDocument();
    await user.click(screen.getByText(/métricas o apartados sin dato/));
    await user.click(within(screen.getByRole("region", { name: "Falta por medir" })).getByRole("button", { name: "VO2max de laboratorio" }));
    expect(within(cardio).getByRole("button", { name: /VO2max de laboratorio/ })).toHaveAttribute("aria-expanded", "true");
  });

  it("lists what is missing, folded, and offers a custom metric where the catalog has none", async () => {
    const { user, backend } = await setup();
    const speed = screen.getByRole("region", { name: /Velocidad y agilidad/ });
    await user.click(within(speed).getByText(/Falta por medir \(1\)/));
    expect(within(speed).getByText(/sin métrica en el catálogo/)).toBeInTheDocument();
    await user.click(within(speed).getByRole("button", { name: "Crear métrica propia" }));
    expect(backend.callsTo("ui:create-metric")).toHaveLength(1);
    const cardio = screen.getByRole("region", { name: /cardiorrespiratoria/ });
    await user.click(within(cardio).getByRole("button", { name: /Abrir|Mostrar|Desplegar/ }));
    expect(within(cardio).getByText("Aún no hay datos en este periodo.")).toBeInTheDocument();
  });

  it("saves a target in SI units and reloads", async () => {
    const { user, backend } = await setup(dashboard(), { save_metric_target: (a) => ({ ...(a.input as object), id: 9 }) });
    await user.click(cardBtn(/Sprint 10 m/));
    await user.click(screen.getByRole("button", { name: "Fijar objetivo" }));
    await user.type(screen.getByLabelText(/Objetivo \(s\)/), "1,80");
    await user.type(screen.getByLabelText(/Fecha límite/), "2027-03-30");
    await user.click(screen.getByRole("button", { name: "Guardar objetivo" }));
    await waitFor(() => expect(backend.callsTo("save_metric_target")).toHaveLength(1));
    expect(backend.callsTo("save_metric_target")[0]!.args).toMatchObject({
      input: { kind: "assessment", ref_id: "sprint-10m", side: "none", value_si: 1.8, due_date: "2027-03-30" },
      today: TODAY,
    });
    await waitFor(() => expect(backend.callsTo("get_dashboard")).toHaveLength(2));
  });

  it("shows a target error from Rust next to the form", async () => {
    const { user } = await setup(dashboard(), {
      save_metric_target: () => {
        throw { kind: "validation", field: "value", message: "El objetivo está fuera del rango plausible de la métrica." };
      },
    });
    await user.click(cardBtn(/Sprint 10 m/));
    await user.click(screen.getByRole("button", { name: "Fijar objetivo" }));
    await user.type(screen.getByLabelText(/Objetivo \(s\)/), "99");
    await user.click(screen.getByRole("button", { name: "Guardar objetivo" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("fuera del rango plausible");
  });

  it("the map reflects saved data with a text legend, never by number of sets", async () => {
    await setup();
    const chest = within(map()).getByRole("checkbox", { name: /Pectoral mayor|Pectoral inferior|Pectoral medio/ });
    expect(chest).toHaveAttribute("data-activity", "trained");
    expect(chest).toHaveAttribute("data-trend", "improving");
    expect(chest.getAttribute("aria-label")).toMatch(/entrenado, 1RM estimado del ejercicio de referencia: en mejora/);
    expect(chest.querySelector(".trend-overlay")).not.toBeNull();
    await userEvent.setup().click(screen.getByRole("radio", { name: "Detrás" }));
    const soleus = within(map()).getByRole("checkbox", { name: /Sóleo/ });
    expect(soleus).toHaveAttribute("data-activity", "selected-untrained");
    expect(soleus.querySelector(".trend-overlay")).toBeNull();
    const legend = screen.getByRole("note", { name: "Leyenda de rendimiento" });
    const all = within(legend).getByText("Todos los colores").closest("details")!;
    for (const t of ["Sin seleccionar", "Seleccionado, no entrenado", "Entrenado", "Evaluado", "En mejora", "Estancado", "Sin datos suficientes"])
      expect(within(all).getByText(t)).toBeInTheDocument();
    // In plain sight, only what the drawing shows: no legend entry for a state nobody has.
    const inSight = [...legend.querySelectorAll(":scope > .legend-item")].map((e) => e.textContent!.trim());
    expect(inSight).toContain("Seleccionado, no entrenado");
    expect(inSight.length).toBeLessThan(7);
    expect(legend).toHaveTextContent("no tamaño ni activación muscular");
  });

  it("lists in plain sight only the states present in the map", async () => {
    const view = dashboard();
    const regions = view.regions.map((r, i) => ({ ...r, activity: i === 0 ? ("trained" as const) : ("unselected" as const), trend: null }));
    await setup({ ...view, regions });
    const legend = screen.getByRole("note", { name: "Leyenda de rendimiento" });
    expect([...legend.querySelectorAll(":scope > .legend-item")].map((e) => e.textContent!.trim())).toEqual(["Sin seleccionar", "Entrenado"]);
  });

  it("clicking a muscle shows its exercises, volume, history, assessment and targets", async () => {
    const { user, backend } = await setup();
    await user.click(within(map()).getByRole("checkbox", { name: /Pectoral mayor|Pectoral inferior|Pectoral medio/ }));
    const panel = await screen.findByRole("complementary");
    await within(panel).findByText("Volumen semanal");
    expect(backend.callsTo("get_muscle_performance")[0]!.args).toMatchObject({ muscleId: "pectoralis-major", period: "three-months" });
    expect(within(panel).getByText(/Estado:/)).toHaveTextContent("Entrenado");
    expect(within(panel).getByText(/Semana del 30 nov/)).toHaveTextContent("6 directas realizadas · 9 planificadas");
    // e1RM history of the reference exercise only, with its own chart.
    expect(within(panel).getByRole("img", { name: /1RM estimado · Press de banca con barra: 2 registros/ })).toBeInTheDocument();
    expect(within(panel).getByText(/1RM estimado en press de banca: 102,5 kg/)).toHaveTextContent("20 nov");
    expect(within(panel).getByText(/1RM estimado · Press de banca con barra: 110 kg/)).toHaveTextContent("En curso (43 %)");
    // Looking at a muscle never changes the saved selection.
    expect(backend.callsTo("set_muscle_selection")).toHaveLength(0);
  });

  it("a muscle without data says so in every section", async () => {
    const { user } = await setup();
    await user.click(screen.getByRole("radio", { name: "Detrás" }));
    await user.click(screen.getByRole("radio", { name: "Delante" }));
    await user.click(within(map()).getByRole("checkbox", { name: /Tibial anterior/ }));
    const panel = await screen.findByRole("complementary");
    await within(panel).findByText("Sin series realizadas.");
    expect(within(panel).getAllByText("Sin ejercicios seleccionados.").length).toBeGreaterThan(0);
    expect(within(panel).getByText("Sin ejercicio de referencia.")).toBeInTheDocument();
    expect(within(panel).getByText("Sin evaluaciones.")).toBeInTheDocument();
    expect(within(panel).getByText("Sin objetivos.")).toBeInTheDocument();
  });
});
