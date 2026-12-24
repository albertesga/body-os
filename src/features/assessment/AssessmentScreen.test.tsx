import { mockIPC } from "@tauri-apps/api/mocks";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import metricsJson from "../../../data/assessments/metrics.json";
import sourcesJson from "../../../data/assessments/sources.json";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { DashboardView } from "../../ipc/bindings/DashboardView";
import type { Measurement } from "../../ipc/bindings/Measurement";
import type { MetricHistory } from "../../ipc/bindings/MetricHistory";
import type { MonthComparison } from "../../ipc/bindings/MonthComparison";
import type { ReadinessCheck } from "../../ipc/bindings/ReadinessCheck";
import type { RecordOutcome } from "../../ipc/bindings/RecordOutcome";
import type { ResultInput } from "../../ipc/bindings/ResultInput";
import { dashboard } from "../../test/dashboardFixtures";
import { AssessmentScreen } from "./AssessmentScreen";
import { categoryLabel } from "./labels";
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
function fakeBackend(
  init: {
    readiness?: ReadinessCheck | null;
    measurements?: Measurement[];
    history?: Partial<Pick<MetricHistory, "threshold" | "latest">>;
    profileBodyMass?: number;
    dashboard?: DashboardView;
  } = {},
) {
  const calls: Call[] = [];
  const state = { readiness: init.readiness ?? null, measurements: [...(init.measurements ?? [])], custom: [] as CustomMetric[] };
  const spec = (id: string) => allMetrics({ ...LIB, custom: state.custom }).find((m) => m.spec.id === id)!.spec;
  mockIPC((cmd, args) => {
    const a = (args ?? {}) as Record<string, unknown>;
    calls.push({ cmd, args: a });
    switch (cmd) {
      case "get_assessment_library":
        return { ...LIB, custom: state.custom };
      case "get_dashboard":
        if (!init.dashboard) throw { kind: "internal", field: null, message: "sin fake para get_dashboard" };
        return init.dashboard;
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
        const h: MetricHistory = { metric: spec(id), measurements: ms, threshold: null, latest: [], ...init.history };
        return h;
      }
      case "get_user_profile":
        return init.profileBodyMass === undefined ? null : { body_mass_kg: init.profileBodyMass };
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
          side_difference: null,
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
        const right = m.sides.find((x) => x.side === "right")?.value;
        const left = m.sides.find((x) => x.side === "left")?.value;
        if (right != null && left != null) m.side_difference = right - left;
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
              kind, point: null, diff: null, diff_pct: null, verdict: "unknown" as const, improved: null, timing_differs: false, both_estimates: false,
            })),
          })),
        };
        return out;
      }
      case "save_custom_metric": {
        const i = a.input as Omit<CustomMetric, "id" | "version" | "archived">;
        const id = a.id as string | null;
        if (id) {
          const old = state.custom.find((c) => c.id === id)!;
          const c: CustomMetric = { ...old, ...i, version: old.version + 1 };
          state.custom = state.custom.map((x) => (x.id === id ? c : x));
          return c;
        }
        const c: CustomMetric = { ...i, id: `custom-${state.custom.length + 1}`, version: 1, archived: false };
        state.custom.push(c);
        return c;
      }
      case "set_custom_metric_archived": {
        const c = { ...state.custom.find((x) => x.id === a.id)!, archived: a.archived as boolean };
        state.custom = state.custom.map((x) => (x.id === c.id ? c : x));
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
              a: { group_id: "1", performed_at: "2026-10-20T08:00:00Z", performed_on: "2026-10-20", value: 74.8, source: "field", side: "none", value_kind: "measured", timing_method: null },
              b: { group_id: "2", performed_at: "2026-12-01T08:00:00Z", performed_on: "2026-12-01", value: 74.0, source: "field", side: "none", value_kind: "measured", timing_method: null },
              diff: -0.8, verdict: "unknown", timing_differs: false, both_estimates: false,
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

/** From the front of the screen: its category, then the test. */
async function openTest(user: ReturnType<typeof userEvent.setup>, name: RegExp) {
  const metric = allMetrics(LIB).find((m) => name.test(m.spec.name))!;
  await user.click(await screen.findByRole("button", { name: new RegExp(`^${categoryLabel(metric.spec.category)}`) }));
  await user.click(screen.getByRole("button", { name }));
}

describe("AssessmentScreen", () => {
  it("starts with the eight categories and an easy first measure, and works without the last values", async () => {
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    const cats = await screen.findByRole("region", { name: "¿Qué quieres medir?" });
    expect(within(cats).getAllByRole("button")).toHaveLength(8);
    // No fake for get_dashboard: the values fail and the screen says nothing about them.
    expect(screen.queryByText(/Empieza por lo más fácil/)).not.toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Tus últimas medidas" })).not.toBeInTheDocument();
  });

  it("invites to start with weight and waist on the first visit", async () => {
    const user = userEvent.setup();
    fakeBackend({ dashboard: { ...dashboard(), dimensions: [] } });
    render(<AssessmentScreen today={TODAY} />);
    expect(await screen.findByText(/Empieza por lo más fácil: tu peso y tu cintura/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Apuntar la cintura" }));
    expect(screen.getByRole("complementary", { name: "Ficha de Cintura" })).toBeInTheDocument();
  });

  it("shows the last value of each measure with its date, and opens its card", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ dashboard: dashboard() });
    render(<AssessmentScreen today={TODAY} />);
    const own = await screen.findByRole("region", { name: "Tus últimas medidas" });
    expect(calls.find((c) => c.cmd === "get_dashboard")!.args).toMatchObject({ period: "all", today: TODAY });
    const weight = within(own).getByRole("button", { name: /^Peso/ });
    expect(weight).toHaveTextContent(/kg/);
    expect(weight).toHaveTextContent(/2026/);
    for (const m of within(own).getAllByRole("button")) expect(m).toHaveTextContent(/Validada|Estimación|Personal/);
    // Training estimates are not measures.
    expect(within(own).queryByRole("button", { name: /Press de banca con barra/ })).not.toBeInTheDocument();
    await user.click(weight);
    expect(screen.getByRole("complementary", { name: "Ficha de Peso" })).toBeInTheDocument();
  });

  it("shows the tests of a category with their evidence class, and goes back", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Potencia y saltos/ }));
    const power = screen.getByRole("region", { name: "Potencia y saltos" });
    for (const name of ["Salto con contramovimiento (CMJ)", "Squat jump (SJ)", "Salto horizontal a pies juntos", "Salto unipodal a distancia", "Salto lateral unipodal", "Lanzamiento de balón medicinal"])
      expect(within(power).getByText(name)).toBeInTheDocument();
    expect(within(power).getByRole("button", { name: /^Squat jump/ })).toHaveTextContent("Validada");
    expect(screen.getByText(/Los dibujos orientan, no muestran la prueba/)).toBeInTheDocument();
    expect(screen.getByRole("heading", { level: 1 })).toHaveFocus();
    await user.click(screen.getByRole("button", { name: "‹ Todas las categorías" }));
    await user.click(screen.getByRole("button", { name: /^Equilibrio y coordinación/ }));
    expect(within(screen.getByRole("region", { name: "Equilibrio y coordinación" })).getByRole("button", { name: "Crear métrica propia" })).toBeInTheDocument();
  });

  it("filters by evidence class", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.selectOptions(await screen.findByLabelText("Tipo de evidencia"), "estimate");
    expect(screen.getByText("VO2max de wearable")).toBeInTheDocument();
    expect(screen.queryByText("Salto con contramovimiento (CMJ)")).not.toBeInTheDocument();
  });

  it("shows the full CMJ card with the verified source and 'sin dato verificado' gaps", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /Salto con contramovimiento/);
    const panel = screen.getByRole("complementary", { name: /Ficha de Salto con contramovimiento/ });
    expect(within(panel).getAllByText("Validada").length).toBeGreaterThan(0);
    expect(within(panel).getByText("Protocolo")).toBeInTheDocument();
    expect(within(panel).getByText(/mensual \(por defecto de la app\)/)).toBeInTheDocument();
    expect(within(panel).getByText(/Markovic G/)).toBeInTheDocument();
    expect(within(panel).getByText(/V · verificada/)).toBeInTheDocument();
    expect(within(panel).getAllByText(/2,4–4,6 %/).length).toBeGreaterThan(0);
    // Each missing statistic says so: CMJ has only a CV range, so ICC has no datum.
    const icc = within(panel).getByText("ICC").closest("li")!;
    expect(icc).toHaveTextContent("ICC sin dato verificado");
    expect(within(panel).getByText(/Markovic et al\. 2004/, { selector: "span" })).toBeInTheDocument();
  });

  it("shows warm-up, rests and stop guidance on a fatiguing card before registering", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Test de Cooper/);
    const prep = screen.getByRole("region", { name: "Antes de empezar" });
    expect(within(prep).getByText("Calentamiento")).toBeInTheDocument();
    expect(within(prep).getByText("Descansos")).toBeInTheDocument();
    expect(within(prep).getByText(/Detén la prueba/)).toBeInTheDocument();
    expect(within(prep).getByText(/sin referencia verificada/)).toBeInTheDocument();
    const button = screen.getByRole("button", { name: "Registrar resultado" });
    expect(prep.compareDocumentPosition(button) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it("blocks a submaximal test when today's check marks a symptom", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "not-cleared", flagged: ["palpitations"] } });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Test de 6 minutos/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    expect(await screen.findByText(/tampoco se ofrecen pruebas submáximas/)).toBeInTheDocument();
    expect(screen.getByText(/consultar con un profesional sanitario/)).toBeInTheDocument();
    expect(screen.queryByRole("form", { name: "Registrar resultado" })).not.toBeInTheDocument();
    expect(calls.some((c) => c.cmd === "record_assessment_result")).toBe(false);
  });

  it("records a non-fatiguing result without the pre-test check and keeps it immutable", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Peso/);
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
    await openTest(user, /Salto con contramovimiento/);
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
    await openTest(user, /Salto con contramovimiento/);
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
    await openTest(user, /^Knee-to-wall/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.type(screen.getByLabelText("Valor (cm), Derecho intento 1"), "11");
    await user.type(screen.getByLabelText("Valor (cm), Izquierdo intento 1"), "8");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const input = calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput;
    expect(input.sides.map((s) => s.side)).toEqual(["right", "left"]);
    expect(screen.getAllByText(/diferencia 3 cm/).length).toBeGreaterThan(0);
  });

  it("requires confirming clean reps for pull-ups and sends body mass and load", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] } });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Dominadas/);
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
    await openTest(user, /^Peso/);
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
    await user.click(await screen.findByRole("button", { name: /^Habilidades y calistenia/ }));
    const skills = screen.getByRole("region", { name: "Habilidades y calistenia" });
    await user.click(within(skills).getByRole("button", { name: "Crear métrica propia" }));
    await user.type(screen.getByLabelText("Nombre"), "Muscle-up estricto");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const panel = await screen.findByRole("complementary", { name: "Ficha de Muscle-up estricto" });
    expect(within(panel).getAllByText("Personal").length).toBeGreaterThan(0);
    expect(within(screen.getByRole("region", { name: "Habilidades y calistenia" })).getByText("Muscle-up estricto")).toBeInTheDocument();
  });

  it("compares two months", async () => {
    const user = userEvent.setup();
    fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: "Comparar meses" }));
    await user.click(screen.getByRole("button", { name: "Comparar" }));
    const row = (await screen.findByText("Peso")).closest("tr")!;
    expect(row).toHaveTextContent("74,8 kg");
    expect(row).toHaveTextContent("−0,8 kg");
    expect(row).toHaveTextContent("sin dato de fiabilidad verificado");
  });

  it("sends load, reps and RIR for a standardized strength set", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] } });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Press banca/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    const form = await screen.findByRole("form", { name: "Registrar resultado" });
    expect(within(form).getByText("Estimación")).toBeInTheDocument();
    await user.type(within(form).getByLabelText("Carga (kg), intento 1"), "80");
    await user.type(within(form).getByLabelText("Repeticiones, intento 1"), "6");
    await user.type(within(form).getByLabelText("RIR, intento 1"), "2");
    await user.click(within(form).getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const a = (calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput).sides[0]!.attempts[0]!;
    expect([a.load_kg, a.reps, a.rir, a.value]).toEqual([80, 6, 2, null]);
  });

  it("prefills body mass from the profile and sends the grip for a dead hang", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] }, profileBodyMass: 70.5 });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Dead hang/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await waitFor(() => expect(screen.getByLabelText("Masa corporal (kg)")).toHaveValue("70,5"));
    await user.type(screen.getByLabelText("Valor (s), intento 1"), "62");
    await user.selectOptions(screen.getByLabelText("Tipo de agarre"), "pronated");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    const input = calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput;
    expect([input.body_mass_kg, input.grip_type]).toEqual([70.5, "pronated"]);
  });

  it("sends the timing method of a sprint and the source of resting heart rate", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend({ readiness: { checked_on: TODAY, outcome: "clear", flagged: [] } });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Sprint 20 m/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    for (const [i, v] of ["3,10", "3,05", "3,12"].entries()) await user.type(await screen.findByLabelText(`Valor (s), intento ${i + 1}`), v);
    await user.selectOptions(screen.getByLabelText("Método de medida"), "photocells");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    expect((calls.find((c) => c.cmd === "record_assessment_result")!.args.input as ResultInput).timing_method).toBe("photocells");

    await user.click(screen.getByRole("button", { name: "‹ Todas las categorías" }));
    await openTest(user, /^Frecuencia cardiaca en reposo/);
    await user.click(screen.getByRole("button", { name: "Registrar resultado" }));
    await user.selectOptions(await screen.findByLabelText("Origen"), "wearable");
    await user.type(screen.getByLabelText("Valor (lpm), intento 1"), "52");
    await user.click(screen.getByRole("button", { name: "Guardar resultado" }));
    await screen.findByText(/No se puede modificar ni borrar/);
    expect((calls.filter((c) => c.cmd === "record_assessment_result").at(-1)!.args.input as ResultInput).measurement_source).toBe("wearable");
  });

  it("explains the comparison: verified threshold, different timing and the conditions of each result", async () => {
    const user = userEvent.setup();
    const pt = (id: string, on: string, value: number, timing: "photocells" | "stopwatch") => ({
      group_id: id, performed_at: `${on}T09:00:00Z`, performed_on: on, value, source: "field" as const, side: "none" as const,
      value_kind: "measured" as const, timing_method: timing,
    });
    const meas = (id: number, on: string, v: number, timing: "photocells" | "stopwatch"): Measurement => ({
      id, metric_id: "sprint-20m", metric_origin: "catalog", metric_version: 1, metric_name: "Sprint 20 m", display_unit: "s",
      evidence_class: "personal", performed_at: `${on}T09:00:00Z`, performed_on: on, side_difference: null,
      sides: [{ side: "none", attempts: [], value: v, best: v, mean: null, measurement_source: "field", value_kind: "measured", exclusion: null, incomplete: false }],
      body_mass_kg: null, external_load_kg: null, grip_type: null, timing_method: timing,
      conditions: { local_time: "09:00", warmup_done: true, surface_or_equipment: null, sleep_quality: 4, hard_training_24h: false, discomfort: null, discomfort_area: null, notes: null },
      stopped_for_symptoms: false, supersedes: null, superseded_by: null, created_at: `${on}T09:00:00Z`,
    });
    fakeBackend({
      measurements: [meas(2, "2026-12-01", 3.1, "stopwatch"), meas(1, "2026-11-01", 3.2, "photocells")],
      history: {
        threshold: { statistic: "mdc95", datum: 0.1278, mdc95: 0.1278, relative: false, population: "Personas sanas", source_id: "logerstedt-2010" },
        latest: [{
          side: "none", source: "field", value: 3.1,
          references: [{ kind: "last", point: pt("1", "2026-11-01", 3.2, "photocells"), diff: -0.1, diff_pct: -3.1, verdict: "within", improved: true, timing_differs: true, both_estimates: false }],
        }],
      },
    });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^Sprint 20 m/);
    const cmp = await screen.findByRole("region", { name: "Comparación" });
    expect(within(cmp).getByText(/método de cronometraje distinto: no comparable directamente/)).toBeInTheDocument();
    expect(within(cmp).getByText(/dentro del error de medición/)).toBeInTheDocument();
    expect(cmp).toHaveTextContent("MDC95 0,13 s (publicado; Logerstedt et al. 2010; Personas sanas)");
    expect(cmp).toHaveTextContent("Condiciones de este resultado: Cronómetro manual · a las 09:00 · con calentamiento · sueño 4/5");
    expect(within(cmp).getByRole("row", { name: /Último resultado/ })).toHaveTextContent("Fotocélulas");
    expect(cmp).toHaveTextContent("Personal");
  });

  it("says when both compared values are estimates and draws estimates dashed", async () => {
    const user = userEvent.setup();
    const est = (id: number, on: string, v: number): Measurement => ({
      id, metric_id: "vo2max-wearable", metric_origin: "catalog", metric_version: 1, metric_name: "VO2max de wearable", display_unit: "ml-kg-min",
      evidence_class: "estimate", performed_at: `${on}T09:00:00Z`, performed_on: on, side_difference: null,
      sides: [{ side: "none", attempts: [], value: v, best: v, mean: null, measurement_source: "wearable", value_kind: "estimated", exclusion: null, incomplete: false }],
      body_mass_kg: null, external_load_kg: null, grip_type: null, timing_method: null,
      conditions: { local_time: null, warmup_done: null, surface_or_equipment: null, sleep_quality: null, hard_training_24h: null, discomfort: null, discomfort_area: null, notes: null },
      stopped_for_symptoms: false, supersedes: null, superseded_by: null, created_at: `${on}T09:00:00Z`,
    });
    fakeBackend({
      measurements: [est(2, "2026-12-01", 49), est(1, "2026-11-01", 48)],
      history: {
        latest: [{
          side: "none", source: "wearable", value: 49,
          references: [{
            kind: "last",
            point: { group_id: "1", performed_at: "2026-11-01T09:00:00Z", performed_on: "2026-11-01", value: 48, source: "wearable", side: "none", value_kind: "estimated", timing_method: null },
            diff: 1, diff_pct: 2.1, verdict: "unknown", improved: true, timing_differs: false, both_estimates: true,
          }],
        }],
      },
    });
    render(<AssessmentScreen today={TODAY} />);
    await openTest(user, /^VO2max de wearable/);
    const cmp = await screen.findByRole("region", { name: "Comparación" });
    expect(cmp).toHaveTextContent("sin dato de fiabilidad verificado; no se puede saber si el cambio supera el error; ambos valores son estimaciones");
    const chart = screen.getByRole("img", { name: /Evolución con 2 fechas/ });
    expect(chart.querySelector("path")).toHaveAttribute("stroke-dasharray", "6 5");
    expect(within(chart).getByText(/estimación$/)).toBeInTheDocument();
  });

  it("edits a custom metric as a new version and archives it without hiding its history", async () => {
    const user = userEvent.setup();
    const { calls } = fakeBackend();
    render(<AssessmentScreen today={TODAY} />);
    await user.click(await screen.findByRole("button", { name: /^Habilidades y calistenia/ }));
    const skills = screen.getByRole("region", { name: "Habilidades y calistenia" });
    await user.click(within(skills).getByRole("button", { name: "Crear métrica propia" }));
    await user.type(screen.getByLabelText("Nombre"), "Muscle-up estricto");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    await user.click(await screen.findByRole("button", { name: "Editar métrica propia" }));
    const name = screen.getByLabelText("Nombre");
    await user.clear(name);
    await user.type(name, "Muscle-up en anillas");
    await user.click(screen.getByRole("button", { name: "Guardar" }));
    const panel = await screen.findByRole("complementary", { name: "Ficha de Muscle-up en anillas" });
    expect(panel).toHaveTextContent("Versión2");
    expect(calls.filter((c) => c.cmd === "save_custom_metric").at(-1)!.args.id).toBe("custom-1");

    await user.click(within(panel).getByRole("button", { name: "Editar métrica propia" }));
    await user.click(screen.getByRole("button", { name: "Archivar" }));
    await screen.findByRole("complementary", { name: "Ficha de Muscle-up en anillas" });
    await user.click(screen.getByRole("button", { name: "Cerrar" }));
    expect(screen.queryByText("Muscle-up en anillas")).not.toBeInTheDocument();
    await user.click(screen.getByLabelText(/Mostrar archivadas y obsoletas/));
    await user.click(screen.getByRole("button", { name: /Muscle-up en anillas/ }));
    const archived = screen.getByRole("complementary", { name: "Ficha de Muscle-up en anillas" });
    expect(within(archived).getAllByText("Archivada").length).toBeGreaterThan(0);
    expect(within(archived).queryByRole("button", { name: "Registrar resultado" })).not.toBeInTheDocument();
    expect(within(archived).getByRole("region", { name: "Historial de resultados" })).toBeInTheDocument();
  });
});
