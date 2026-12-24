import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import type { DecisionInput } from "../../ipc/bindings/DecisionInput";
import type { RecommendationFeedback } from "../../ipc/bindings/RecommendationFeedback";
import type { RuleRecommendation } from "../../ipc/bindings/RuleRecommendation";
import { mockBackend } from "../../test/fixtures";
import { ALL_RECS, GOAL, POWER, RECOVERY, SIDES, STAGNATION, VOLUME, view } from "../../test/recommendations";
import { RecommendationsScreen } from "./RecommendationsScreen";
import { ALL_FIXED_TEXTS } from "./labels";

const TODAY = "2026-12-10";
type Handler = (a: Record<string, unknown>) => unknown;

function setup(items: RuleRecommendation[], extra: Record<string, Handler> = {}) {
  const user = userEvent.setup();
  let current = [...items];
  const onNavigate = vi.fn();
  const backend = mockBackend(
    {},
    {
      get_recommendations: () => view(current),
      get_training_settings: () => ({ weight_unit: "kg", equipment_increments: [] }),
      decide_recommendation: (a) => {
        const input = a.input as DecisionInput;
        current = current.filter((r) => r.key !== input.key);
        return view(current, { hidden: items.length - current.length });
      },
      ...extra,
    },
  );
  render(<RecommendationsScreen today={TODAY} onNavigate={onNavigate} />);
  return { user, backend, onNavigate };
}

const callsOf = (b: ReturnType<typeof setup>["backend"], cmd: string) => b.calls.filter((c) => c.cmd === cmd);
const card = (name: RegExp) => screen.findByRole("article", { name });

// Words that would read as a diagnosis or a medical cause. The app never names them.
const FORBIDDEN = /lesi[oó]n|lesionad|tendinitis|tendinopat|rotura|desgarro|sobreentrenamiento|patolog|diagn[oó]stico de|enfermedad|s[ií]ndrome|inflamaci|d[eé]ficit de fuerza|falta de fuerza(?! en)|debilidad/i;

describe("RecommendationsScreen", () => {
  it("shows an honest empty state with missing data per rule", async () => {
    const { user } = setup([]);
    expect(await screen.findByText("Sin consejos con tus datos actuales")).toBeInTheDocument();
    await user.click(screen.getByText("Qué comprobamos"));
    const coverage = screen.getByRole("list", { name: "Estado de cada regla" });
    expect(within(coverage).getAllByText(/faltan datos para evaluarla/)).toHaveLength(6);
    expect(screen.queryByRole("article")).toBeNull();
  });

  it("explains a stagnation: sessions with mark and RIR, rule with labelled thresholds, options and confidence", async () => {
    setup([STAGNATION]);
    const c = await card(/Estancamiento de un ejercicio/);
    expect(within(c).getByText(/Press de banca con barra: tu mejor 1RM estimado/)).toBeInTheDocument();
    const rows = within(c).getAllByRole("row").slice(1);
    expect(rows).toHaveLength(4);
    expect(rows[3]).toHaveTextContent("95 kg");
    expect(rows[3]).toHaveTextContent("1,5");
    expect(within(c).getByText("exercise-stagnation")).toBeInTheDocument();
    expect(within(c).getByText(/Semanas sin mejora: 3 semanas/)).toHaveTextContent("criterio de producto, sin fuente");
    expect(within(c).getByText(/Sesiones mínimas en esas semanas: 3 sesiones/)).toHaveTextContent("heurística de práctica habitual");
    const options = within(within(c).getByRole("region", { name: "Qué podrías hacer" })).getAllByRole("listitem");
    expect(options).toHaveLength(5);
    const conf = within(c).getByRole("region", { name: "Confianza" });
    expect(conf).toHaveTextContent("Confianza baja · 4 datos usados (mínimo de la regla: 3)");
    expect(conf).toHaveTextContent("datos justos para la regla");
    expect(conf).toHaveTextContent("valores estimados");
    expect(conf).not.toHaveTextContent("%");
    expect(c).toHaveTextContent("No es un diagnóstico médico.");
    expect(c).toHaveTextContent("No se ha cambiado nada de tu plan.");
  });

  it("shows at first glance the drawing, the finding, the options and the notices, with the reasons folded", async () => {
    setup([STAGNATION, SIDES]);
    const c = await card(/Estancamiento de un ejercicio/);
    expect(within(c).getByRole("heading", { name: "Press de banca con barra: 3 semanas sin mejorar tu marca" })).toBeInTheDocument();
    await waitFor(() => expect(c.querySelector(".art-frame")).toBeInTheDocument());
    expect(c).toHaveAttribute("data-zone", "push");
    const why = within(c).getByText("Por qué te lo decimos").closest("details")!;
    expect(why).not.toHaveAttribute("open");
    for (const name of ["Datos", "Regla", "Confianza"]) expect(why.querySelector(`section[aria-label="${name}"]`)).toBeInTheDocument();
    for (const text of [/tu mejor 1RM estimado/, "No es un diagnóstico médico.", "Qué podrías hacer"]) expect(why).not.toContainElement(within(c).getByText(text));
    const sides = await card(/Diferencia entre lados/);
    const warning = within(sides).getByText(/Una diferencia entre lados no indica por sí sola un problema/);
    expect(within(sides).getByText("Por qué te lo decimos").closest("details")).not.toContainElement(warning);
  });

  it("shows the volume deficit per week, indirect sets apart and alternatives", async () => {
    setup([VOLUME]);
    const c = await card(/Volumen por debajo/);
    expect(c).toHaveTextContent("déficit de 4 y 3 series");
    expect(within(c).getByRole("columnheader", { name: "Indirectas" })).toBeInTheDocument();
    expect(within(c).getByText("Jalón al pecho")).toBeInTheDocument();
    expect(within(c).getByText("Remo sentado en polea")).toBeInTheDocument();
  });

  it("accepting only records the decision and offers to open the plan", async () => {
    const { user, backend, onNavigate } = setup([VOLUME]);
    const c = await card(/Volumen por debajo/);
    await user.click(within(c).getByRole("button", { name: "Lo tendré en cuenta" }));
    expect(callsOf(backend, "decide_recommendation")[0]?.args).toMatchObject({
      input: { key: VOLUME.key, evidence_key: VOLUME.evidence_key, decision: "accepted", reason: null, fatigue: null },
      today: TODAY,
    });
    // Nothing but the decision is sent: no plan, calendar or goal command.
    const cmds = backend.calls.map((x) => x.cmd);
    expect(cmds.filter((x) => /plan|calendar|goal|workout|metric_target|assessment/.test(x))).toEqual([]);
    const banner = await screen.findByText(/^Anotado/);
    expect(banner).toHaveTextContent("No se ha cambiado nada de tu plan.");
    await user.click(screen.getAllByRole("button", { name: "Abrir plan" })[0]!);
    expect(onNavigate).toHaveBeenCalledWith("plan", null);
  });

  it("says that advice is hidden instead of claiming that there is nothing", async () => {
    setup([], { get_recommendations: () => view([], { coverage: [], hidden: 1 }) });
    expect(await screen.findByText(/No hay consejos nuevos\. 1 consejo queda oculto por tus decisiones\./)).toBeInTheDocument();
  });

  it("dismisses with a reason", async () => {
    const { user, backend } = setup([SIDES]);
    const c = await card(/Diferencia entre lados/);
    await user.click(within(c).getByRole("button", { name: "No me sirve" }));
    await user.selectOptions(within(c).getByLabelText("Motivo (opcional)"), "already-known");
    await user.click(within(c).getByRole("button", { name: "Quitar consejo" }));
    expect(callsOf(backend, "decide_recommendation")[0]?.args).toMatchObject({ input: { decision: "dismissed", reason: "already-known" } });
    expect(await screen.findByText("Sin consejos con tus datos actuales")).toBeInTheDocument();
  });

  it("reloads when the recommendation is stale and saves nothing", async () => {
    const { user, backend } = setup([STAGNATION], {
      decide_recommendation: () => {
        throw { kind: "stale", message: "Recomendación desactualizada." };
      },
    });
    const c = await card(/Estancamiento/);
    await user.click(within(c).getByRole("button", { name: "Ahora no" }));
    expect(await screen.findByText(/han cambiado: se ha recalculado/)).toBeInTheDocument();
    expect(callsOf(backend, "get_recommendations")).toHaveLength(2);
  });

  it("shows recovery trends, recent sessions and the optional fatigue question", async () => {
    const { user, backend } = setup([RECOVERY]);
    const c = await card(/Deterioro repetido/);
    expect(within(c).getByRole("region", { name: "Prensión manual · derecho" })).toBeInTheDocument();
    expect(within(c).getByRole("region", { name: "Sentadilla con barra" })).toBeInTheDocument();
    const recent = within(c).getByRole("columnheader", { name: "Días desde la anterior" }).closest("table")!;
    expect(within(recent).getAllByRole("row")).toHaveLength(3);
    expect(recent).toHaveTextContent("140 s");
    expect(c).toHaveTextContent("profesional sanitario");
    await user.click(within(c).getByRole("radio", { name: "4 · Bastante" }));
    await user.click(within(c).getByRole("button", { name: "Ahora no" }));
    expect(callsOf(backend, "decide_recommendation")[0]?.args).toMatchObject({ input: { decision: "ignored", fatigue: 4 } });
  });

  it("shows both sides, the difference, its trend and the warning", async () => {
    setup([SIDES]);
    const c = await card(/Diferencia entre lados/);
    expect(c).toHaveTextContent("diferencia 20 cm (13 %)");
    const evolution = within(c).getByRole("columnheader", { name: "Derecho" }).closest("table")!;
    expect(within(evolution).getAllByRole("row")).toHaveLength(4);
    expect(c).toHaveTextContent("la diferencia aumenta");
    expect(c).toHaveTextContent(
      "No es un diagnóstico. Una diferencia entre lados no indica por sí sola un problema; si hay dolor o molestias, consulta a un profesional sanitario.",
    );
  });

  it("proposes the intermediate step of a stalled skill goal and opens the goal", async () => {
    const { user, onNavigate } = setup([GOAL]);
    const c = await card(/Objetivo sin progreso/);
    expect(c).toHaveTextContent("Escalón intermedio de 9 s antes de «L-sit de 10 segundos»");
    expect(c).toHaveTextContent("criterio de producto");
    await user.click(within(c).getAllByRole("button", { name: "Abrir objetivo" })[0]!);
    expect(onNavigate).toHaveBeenCalledWith("goal", "7");
  });

  it("says 'sin intentos registrados' when a stalled goal has no entries", async () => {
    setup([{ ...GOAL, evidence: { ...GOAL.evidence, entries_in_window: 0 } as RuleRecommendation["evidence"] }]);
    const c = await card(/Objetivo sin progreso/);
    expect(c).toHaveTextContent("sin intentos registrados");
    expect(c).not.toHaveTextContent("estancado");
  });

  it("shows power measurements with their conditions and the fatigue/conditions warning", async () => {
    setup([POWER]);
    const c = await card(/Caída repetida de potencia/);
    const table = within(c).getByRole("columnheader", { name: "Condiciones" }).closest("table")!;
    const rows = within(table).getAllByRole("row").slice(1);
    expect(rows).toHaveLength(3);
    expect(rows[0]).toHaveTextContent("a las 18:00 · con calentamiento · Tarima");
    expect(rows[1]).toHaveTextContent("sin calentamiento · Césped");
    expect(c).toHaveTextContent("Puede deberse a fatiga o a cambios en las condiciones del test. No indica por sí solo falta de fuerza.");
    expect(c).toHaveTextContent("Sentadilla con barra: 120 kg → 125 kg (mejora)");
  });

  it("never uses diagnostic wording and refers to a professional whenever pain is mentioned", async () => {
    setup(ALL_RECS);
    await screen.findAllByRole("article");
    const sentences = [...ALL_FIXED_TEXTS, ...(document.body.textContent ?? "").split(/(?<=\.)\s/)];
    for (const t of sentences) {
      // The power warning itself says it does NOT indicate a lack of strength.
      const text = t.replace("No indica por sí solo falta de fuerza.", "");
      expect(text).not.toMatch(FORBIDDEN);
    }
    const SYMPTOMS = /dolor|molesti|mareo|s[ií]ntoma/i;
    for (const t of ALL_FIXED_TEXTS.filter((x) => SYMPTOMS.test(x))) expect(t).toMatch(/profesional sanitario/);
    for (const a of screen.getAllByRole("article")) {
      // Every card carries the fixed notices, and a professional whenever symptoms appear.
      expect(a).toHaveTextContent("No es un diagnóstico médico.");
      expect(a).toHaveTextContent("No se ha cambiado nada de tu plan.");
      if (SYMPTOMS.test(a.textContent ?? "")) expect(a).toHaveTextContent("profesional sanitario");
    }
  });
});

describe("Historial y utilidad", () => {
  const feedback = (decisions: RecommendationFeedback["decisions"], restorable: string[]): RecommendationFeedback => ({
    decisions,
    total: decisions.length,
    page: 0,
    usefulness: [
      { rule_id: "power-decline", accepted: 1, ignored: 1, dismissed: 1, reasons: [["incorrect", 1]], acceptance_pct: null },
      { rule_id: "side-difference", accepted: 3, ignored: 1, dismissed: 1, reasons: [["already-known", 1]], acceptance_pct: 60 },
    ],
    restorable,
  });

  it("lists decisions, shows usefulness with 'pocas decisiones' and restores a dismissal", async () => {
    const dismissed = {
      id: 9,
      key: SIDES.key,
      rule_id: "side-difference" as const,
      rule_version: 1,
      evidence_key: SIDES.evidence_key,
      decision: "dismissed" as const,
      reason: "already-known" as const,
      fatigue: null,
      confidence: "moderate" as const,
      decided_at: "2026-12-09T10:00:00Z",
      snapshot: SIDES,
    };
    const { user, backend } = setup([], { get_recommendation_feedback: () => feedback([dismissed], [SIDES.key]) });
    await user.click(await screen.findByRole("button", { name: "Tus decisiones" }));
    const use = await screen.findByRole("region", { name: "Utilidad por regla" });
    const power = within(use).getByRole("row", { name: /Caída repetida de potencia/ });
    expect(power).toHaveTextContent("111incorrecta: 1pocas decisiones");
    expect(within(use).getByRole("row", { name: /Diferencia entre lados/ })).toHaveTextContent("60 %");
    const hist = screen.getByRole("region", { name: "Historial de decisiones" });
    expect(within(hist).getByRole("row", { name: /Salto a una pierna/ })).toHaveTextContent("No me sirveya lo sabía");
    await user.click(within(hist).getByRole("button", { name: "Recuperar" }));
    expect(callsOf(backend, "decide_recommendation")[0]?.args).toMatchObject({
      input: { key: SIDES.key, evidence_key: SIDES.evidence_key, decision: "restored", reason: null, fatigue: null },
    });
    expect(await screen.findByText(/volverá a salir en Consejos/)).toBeInTheDocument();
  });
});

describe("Reglas", () => {
  it("edits a threshold showing default, range and origin, and shows Rust's validation error", async () => {
    const { user, backend } = setup([], {
      save_recommendation_settings: () => {
        throw { kind: "validation", message: "Semanas sin mejora: fuera de rango (2–12)." };
      },
    });
    await user.click(await screen.findByRole("button", { name: "Ajustar las reglas" }));
    const field = await screen.findByLabelText("Semanas sin mejora");
    expect(field).toHaveAccessibleDescription("Por defecto 3 semanas · rango 2–12 · criterio de producto, sin fuente");
    await user.clear(field);
    await user.type(field, "1");
    await user.click(screen.getByRole("button", { name: "Guardar umbrales" }));
    expect(callsOf(backend, "save_recommendation_settings")[0]?.args).toMatchObject({ settings: { stagnation_weeks: 1 } });
    expect(await screen.findByRole("alert")).toHaveTextContent("fuera de rango");
  });

  it("saves weekly targets per muscle group and removes an emptied one", async () => {
    const { user, backend } = setup([], { save_volume_targets: (a) => a.targets });
    await user.click(await screen.findByRole("button", { name: "Ajustar las reglas" }));
    const targets = await screen.findByRole("region", { name: "Objetivos semanales por grupo" });
    const inputs = within(targets).getAllByRole("spinbutton");
    expect(inputs.length).toBeGreaterThan(3);
    const back = inputs.find((i) => (i as HTMLInputElement).value === "10")!;
    await user.clear(back);
    const other = inputs.find((i) => i !== back)!;
    await user.type(other, "12");
    await user.click(screen.getByRole("button", { name: "Guardar objetivos" }));
    const sent = callsOf(backend, "save_volume_targets")[0]?.args.targets as { group_id: string; weekly_direct_sets: number | null }[];
    expect(sent).toContainEqual({ group_id: "back", weekly_direct_sets: null });
    expect(sent.filter((t) => t.weekly_direct_sets === 12)).toHaveLength(1);
  });
});
