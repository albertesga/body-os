import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import metricsJson from "../../../data/assessments/metrics.json";
import sourcesJson from "../../../data/assessments/sources.json";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { Measurement } from "../../ipc/bindings/Measurement";
import type { MetricHistory } from "../../ipc/bindings/MetricHistory";
import type { MonthComparison } from "../../ipc/bindings/MonthComparison";
import type { ReadinessCheck } from "../../ipc/bindings/ReadinessCheck";
import type { RecordOutcome } from "../../ipc/bindings/RecordOutcome";
import type { ResultInput } from "../../ipc/bindings/ResultInput";
import { AssessmentScreen } from "./AssessmentScreen";
import { allMetrics } from "./model";

const LIB: AssessmentLibrary = {
  catalog: {
    version: metricsJson.version,
    metrics: metricsJson.metrics as unknown as AssessmentLibrary["catalog"]["metrics"],
    sources: sourcesJson.sources as unknown as AssessmentLibrary["catalog"]["sources"],
  },
  custom: [],
  stop_text: "Detén la prueba ante dolor, mareo, dolor u opresión en el pecho.",
  referral_text: "Te recomendamos consultar con un profesional sanitario antes de hacer pruebas de alta intensidad.",
};

type Call = { cmd: string; args: Record<string, unknown> };

/** Small fake of the assessment commands; scoring is checked in Rust tests. */
function fakeBackend(init: { readiness?: ReadinessCheck | null; measurements?: Measurement[] } = {}) {
  const calls: Call[] = [];
  const state = { readiness: init.readiness ?? null, measurements: [...(init.measurements ?? [])], custom: [] as CustomMetric[] };
  const spec = (id: string) => allMetrics({ ...LIB, custom: state.custom }).find((m) => m.spec.id === id)!.spec;
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    switch (cmd) {
      case "get_assessment_library":
        return { ...LIB, custom: state.custom };
      case "get_readiness_check":
        return state.readiness;
      case "submit_readiness_check": {
        const flagged = a.flagged as ReadinessCheck["flagged"];
        state.readiness = {
          checked_on: a.today as string,
          flagged,
          outcome: flagged.some((f) => f !== "no-experience") ? "not-cleared" : flagged.length ? "caution" : "clear",
        };
        return state.readiness;
      }
      case "get_metric_history": {
        const id = a.metricId as string;
        const ms = state.measurements.filter((m) => m.metric_id === id);
        const h: MetricHistory = { metric: spec(id), measurements: ms, threshold: null, latest: [] };
        return h;
      }
      case "record_assessment_result": {
        const input = a.input as ResultInput;
        const s = spec(input.metric_id);
        const factor = s.display_unit === "cm" ? 0.01 : 1;
        const m: Measurement = {
          id: state.measurements.length + 1,
          metric_id: input.metric_id,
          metric_origin: s.origin,
          metric_version: 1,
          metric_name: s.name,
          display_unit: s.display_unit,
          evidence_class: s.evidence_class,
          performed_at: input.performed_at,
          performed_on: input.performed_on,
          sides: input.sides.map((side) => {
            const vals = side.attempts.filter((x) => x.valid && x.value !== null).map((x) => (x.value as number) * factor);
            return {
              side: side.side,
              attempts: [],
              value: vals.length ? Math.max(...vals) : null,
              best: vals.length ? Math.max(...vals) : null,
              mean: vals.length ? vals.reduce((p, c) => p + c, 0) / vals.length : null,
              measurement_source: input.measurement_source,
              value_kind: input.measurement_source === "wearable" ? "estimated" : "measured",
              exclusion: null,
              incomplete: false,
            };
          }),
          body_mass_kg: input.body_mass_kg,
          external_load_kg: input.external_load_kg,
          grip_type: input.grip_type,
          timing_method: input.timing_method,
          conditions: input.conditions,
          stopped_for_symptoms: false,
          supersedes: (a.supersedes as number | null) ?? null,
          superseded_by: null,
          created_at: "2026-12-10T12:00:00Z",
        };
        if (m.supersedes !== null) {
          const old = state.measurements.find((x) => x.id === m.supersedes)!;
          old.superseded_by = m.id;
        }
        state.measurements.unshift(m);
        const out: RecordOutcome = {
          measurement: m,
          referral: null,
          comparison: m.sides.map((sd) => ({
            side: sd.side,
            source: sd.measurement_source,
            value: sd.value,
            references: (["last", "best", "three-months", "six-months", "twelve-months"] as const).map((kind) => ({
              kind, point: null, diff: null, diff_pct: null, verdict: "unknown" as const, improved: null,
            })),
          })),
        };
        return out;
      }
      case "save_custom_metric": {
        const i = a.input as Omit<CustomMetric, "id" | "version" | "archived">;
        const c: CustomMetric = { ...i, id: `custom-${state.custom.length + 1}`, version: 1, archived: false };
        state.custom.push(c);
        return c;
      }
      case "compare_assessment_months": {
        const r: MonthComparison = {
          month_a: a.monthA as string,
          month_b: a.monthB as string,
          rows: [
            {
              metric_id: "body-mass", metric_name: "Peso", display_unit: "kg", evidence_class: "personal", direction: "neutral",
              side: "none", source: "field",
              a: { group_id: "1", performed_at: "2026-10-20T08:00:00Z", performed_on: "2026-10-20", value: 74.8, source: "field", side: "none" },
              b: { group_id: "2", performed_at: "2026-12-01T08:00:00Z", performed_on: "2026-12-01", value: 74.0, source: "field", side: "none" },
              diff: -0.8, verdict: "unknown",
            },
          ],
        };
        return r;
      }
      default:
        throw { kind: "internal", field: null, message: `sin fake para ${cmd}` };
    }
  });
  return { calls, state };
}

const TODAY = "2026-12-10";

describe("AssessmentScreen", () => {
  it("lists the categories and the power tests, with empty categories offering a custom metric", async () => {
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    const power = await screen.findByRole("region", { name: "B. Potencia y saltos" });
    for (const name of ["Salto con contramovimiento (CMJ)", "Squat jump (SJ)", "Salto horizontal a pies juntos", "Salto unipodal a distancia", "Salto lateral unipodal", "Lanzamiento de balón medicinal"])
      expect(within(power).getByText(name)).toBeInTheDocument();
    const balance = screen.getByRole("region", { name: "F. Equilibrio y coordinación" });
    expect(within(balance).getByRole("button", { name: "Crear métrica propia" })).toBeInTheDocument();
  });

  it("filters by evidence class", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await screen.findByText("Salto con contramovimiento (CMJ)");
    await user.selectOptions(screen.getByLabelText("Tipo de evidencia"), "estimate");
    expect(screen.getByText("VO2max de wearable")).toBeInTheDocument();
    expect(screen.queryByText("Salto con contramovimiento (CMJ)")).not.toBeInTheDocument();
  });

  it("shows the full CMJ card with the verified source and 'sin dato verificado' gaps", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /Salto con contramovimiento/ }));
    const panel = screen.getByRole("complementary", { name: /Ficha de Salto con contramovimiento/ });
    expect(within(panel).getAllByText("Validada").length).toBeGreaterThan(0);
    expect(within(panel).getByText("Protocolo")).toBeInTheDocument();
    expect(within(panel).getByText(/mensual \(por defecto de la app\)/)).toBeInTheDocument();
    expect(within(panel).getByText(/Markovic G/)).toBeInTheDocument();
    expect(within(panel).getByText(/V · verificada/)).toBeInTheDocument();
    expect(within(panel).getAllByText(/2,4–4,6 %/).length).toBeGreaterThan(0);
    // A metric without data says so.
    await user.click(screen.getByRole("button", { name: /^Dead hang/ }));
    expect(await screen.findByText(/sin dato verificado/)).toBeInTheDocument();
  });

  it("records a non-fatiguing result without the pre-test check and keeps it immutable", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Peso/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.type(screen.getByLabelText("Valor (kg), intento 1"), "74,2");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    expect(await screen.findByText(/No se puede modificar ni borrar/)).toBeInTheDocument();
    const rec = calls.find((c) => c.cmd === "record_assessment_result")!;
    expect((rec.args.input as ResultInput).sides[0]!.attempts[0]!.value).toBe(74.2);
    expect(calls.some((c) => c.cmd === "get_readiness_check")).toBe(false);
    expect(within(screen.getByRole("region", { name: "Comparación" })).getAllByText("sin dato").length).toBe(5);
  });

  it("asks for today's check before a maximal test and blocks it when a symptom is marked", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /Salto con contramovimiento/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    expect(await screen.findByRole("heading", { name: "Comprobación previa de hoy" })).toBeInTheDocument();
    await user.click(screen.getByLabelText("Mareo o desmayo"));
    await user.click(screen.getByRole("button", { name: "Guardar comprobación" }));
    expect(await screen.findByText(/consultar con un profesional sanitario/)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Registrar resultado" })).not.toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Registrar resultado" })).not.toBeInTheDocument();
  });

  it("records three jumps after a clear check, with the stop guidance visible", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] } });
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /Salto con contramovimiento/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    const form = await screen.findByRole("form", { name: "Registrar resultado" });
    expect(within(form).getByText(/Detén la prueba/)).toBeInTheDocument();
    await user.type(within(form).getByLabelText("Valor (cm), intento 1"), "38");
    await user.type(within(form).getByLabelText("Valor (cm), intento 2"), "40,5");
    await user.type(within(form).getByLabelText("Valor (cm), intento 3"), "39");
    await user.click(within(form).getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const input = calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput;
    expect(input.sides[0]!.attempts.map((x) => x.value)).toEqual([38, 40.5, 39]);
    expect(input.performed_on).toBe(TODAY);
  });

  it("records both sides of knee-to-wall", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Knee-to-wall/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.type(screen.getByLabelText("Valor (cm), Derecho intento 1"), "11");
    await user.type(screen.getByLabelText("Valor (cm), Izquierdo intento 1"), "8");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const input = calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput;
    expect(input.sides.map((s) => s.side)).toEqual(["right", "left"]);
  });

  it("requires confirming clean reps for pull-ups and sends body mass and load", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] } });
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Dominadas/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.type(await screen.findByLabelText("Valor (reps), intento 1"), "12");
    await user.type(screen.getByLabelText("Masa corporal (kg)"), "75");
    await user.type(screen.getByLabelText("Lastre (kg)"), "0");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    expect(await screen.findByText(/Confirma que las repeticiones son limpias/)).toBeInTheDocument();
    await user.click(screen.getByLabelText(/Repeticiones limpias/));
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const input = calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput;
    expect([input.body_mass_kg, input.external_load_kg]).toEqual([75, 0]);
  });

  it("corrects a result as a new one and keeps the old one marked", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Peso/ }));
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.type(screen.getByLabelText("Valor (kg), intento 1"), "47,2");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await user.click(await screen.findByRole("button", { name: /^Corregir resultado/ }));
    const form = screen.getByRole("form", { name: "Corregir resultado" });
    await user.type(within(form).getByLabelText("Valor (kg), intento 1"), "74,2");
    await user.click(within(form).getByRole("button", { name: "Guardar corrección" }));
    await waitFor(() => expect(screen.getByText("Corregido")).toBeInTheDocument());
    expect(calls.filter((c) => c.cmd === "record_assessment_result").at(-1)!.args.supersedes).toBe(1);
  });

  it("creates a custom metric as personal", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    const skills = await screen.findByRole("region", { name: "H. Habilidades y calistenia" });
    await user.click(within(skills).getByRole("button", { name: "Crear métrica propia" }));
    await user.type(screen.getByLabelText("Nombre"), "Muscle-up estricto");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const panel = await screen.findByRole("complementary", { name: "Ficha de Muscle-up estricto" });
    expect(within(panel).getAllByText("Personal").length).toBeGreaterThan(0);
    expect(within(screen.getByRole("region", { name: "H. Habilidades y calistenia" })).getByText("Muscle-up estricto")).toBeInTheDocument();
  });

  it("compares two months", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("tab", { name: "Comparar meses" }));
    await user.click(screen.getByRole("button", { name: "Comparar" }));
    const row = (await screen.findByText("Peso")).closest("tr")!;
    expect(row).toHaveTextContent("74,8 kg");
    expect(row).toHaveTextContent("−0,8 kg");
    expect(row).toHaveTextContent("sin dato de fiabilidad verificado");
  });
});
