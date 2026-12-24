import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { Report } from "../../ipc/bindings/Report";
import type { ReportMeta } from "../../ipc/bindings/ReportMeta";
import { mockBackend } from "../../test/fixtures";
import annualJson from "../../test/reports/annual.json";
import monthlyJson from "../../test/reports/monthly.json";
import { ReportsScreen } from "./ReportsScreen";

// Snapshots serialized by the Rust renderer's own sample (crates/report-pdf), so the
// shape is exactly what `get_report` returns.
const MONTHLY = monthlyJson as unknown as Report;
const ANNUAL = annualJson as unknown as Report;
const TODAY = "2026-12-10";

const meta = (id: number, r: Report): ReportMeta => ({
  id,
  kind: r.kind,
  period: r.period,
  generated_at: r.generated_at,
  format_version: r.format_version,
  metric_version: r.metric_version,
});

function setup(extra: Record<string, (a: Record<string, unknown>) => unknown> = {}, reports: Record<number, Report> = { 1: MONTHLY }) {
  const user = userEvent.setup();
  const stored = new Map(Object.entries(reports).map(([k, v]) => [Number(k), v]));
  const backend = mockBackend(
    {},
    {
      list_reports: () => [...stored].map(([id, r]) => meta(id, r)).reverse(),
      get_report: (a) => stored.get(a.reportId as number),
      delete_report: (a) => {
        stored.delete(a.reportId as number);
        return null;
      },
      generate_monthly_report: () => {
        stored.set(7, MONTHLY);
        return meta(7, MONTHLY);
      },
      generate_annual_report: () => {
        stored.set(8, ANNUAL);
        return meta(8, ANNUAL);
      },
      ...extra,
    },
  );
  render(<ReportsScreen today={TODAY} />);
  return { user, backend };
}

const callsOf = (b: ReturnType<typeof setup>["backend"], cmd: string) => b.calls.filter((c) => c.cmd === cmd);

const sectionNames = () => screen.getAllByRole("heading", { level: 3 }).map((h) => h.textContent ?? "").filter((t) => /^\d+\. /.test(t));
/** The last saved report opens by itself; its sections start folded. */
const unfold = async (user: ReturnType<typeof setup>["user"]) => user.click(await screen.findByRole("button", { name: "Desplegar todo" }));

describe("ReportsScreen", () => {
  it("opens the last generated report by itself, without generating anything, and lets the user choose another", async () => {
    const { user, backend } = setup({}, { 1: { ...MONTHLY, generated_at: "2026-12-01T08:00:00Z" }, 2: { ...ANNUAL, generated_at: "2026-11-01T08:00:00Z" } });
    expect(await screen.findByRole("heading", { level: 1, name: "noviembre de 2026" })).toBeInTheDocument();
    expect(callsOf(backend, "get_report").map((c) => c.args)).toEqual([{ reportId: 1 }]);
    expect(backend.calls.some((c) => c.cmd.startsWith("generate_"))).toBe(false);
    await user.click(screen.getByText("Otros periodos"));
    await user.click(screen.getByRole("button", { name: /Informe anual · 2026/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "2026" })).toBeInTheDocument();
  });

  it("generates the previous month's report and shows its 15 sections from the snapshot", async () => {
    const { user, backend } = setup({}, {});
    expect(await screen.findByText(/Aún no has generado ningún informe/)).toBeInTheDocument();
    expect(screen.getByLabelText("Mes")).toHaveValue("2026-11");
    await user.click(screen.getByRole("button", { name: "Generar informe mensual" }));
    expect(callsOf(backend, "generate_monthly_report")[0]?.args).toMatchObject({ month: "2026-11", today: TODAY });
    expect(await screen.findByRole("heading", { level: 1, name: "noviembre de 2026" })).toBeInTheDocument();
    // First a glance; the fifteen sections are there, folded.
    expect(screen.getByRole("region", { name: "Un vistazo" })).toHaveTextContent(/entrenamientos/);
    expect(screen.getByRole("img", { name: "Músculos entrenados o medidos en el periodo" })).toBeInTheDocument();
    expect(sectionNames()).toHaveLength(15);
    for (const t of ["Resumen del mes", "Adherencia semanal", "Evolución muscular", "Cardio y VO2max", "Métricas que faltan por medir", "Próximas prioridades"])
      expect(sectionNames().some((n) => n.endsWith(t))).toBe(true);
    expect(screen.queryByRole("article", { name: "Sprint 10 m" })).toBeNull();
    await user.click(screen.getByRole("button", { name: "Desplegar todo" }));
    expect(await screen.findByRole("article", { name: "Sprint 10 m" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Plegar todo" }));
    await waitFor(() => expect(screen.queryByRole("article", { name: "Sprint 10 m" })).toBeNull());
    // Read only: nothing is recomputed after generation.
    expect(callsOf(backend, "get_report")).toHaveLength(1);
    expect(document.body.textContent).not.toMatch(/puntuaci|score|nota global de/i);
  });

  it("states every comparison in words, with the reliability tag and without verdicts on neutral metrics", async () => {
    const { user } = setup();
    await unfold(user);
    const sprint = await screen.findByRole("article", { name: "Sprint 10 m" });
    const prev = within(sprint).getByRole("row", { name: /Mes anterior/ });
    expect(prev).toHaveTextContent("Deterioro observado · sin dato de fiabilidad");
    expect(prev).toHaveTextContent("+0,05 s");
    expect(within(sprint).getByRole("row", { name: /Hace 1 año/ })).toHaveTextContent("Sin datos suficientes");
    const cmj = screen.getByRole("article", { name: /Salto con contramovimiento/ });
    expect(within(cmj).getByRole("row", { name: /Mes anterior/ })).toHaveTextContent("Cambio posiblemente no significativo");
    // A CV-based threshold says the MDC95 is derived, with its source and population.
    expect(cmj).toHaveTextContent("MDC95 9,7 % del valor derivado del CV (fuente simulada, datos de prueba; simulada)");
    const weight = screen.getByRole("article", { name: "Peso corporal" });
    expect(within(weight).getByRole("row", { name: /Mes anterior/ })).toHaveTextContent("Cambio observado, sin valoración");
    expect(within(weight).queryByText(/Mejora|Deterioro/)).toBeNull();
    expect(screen.getByRole("figure", { name: "Mapa del periodo" })).toBeInTheDocument();
    expect(screen.getByRole("progressbar", { name: "Progreso de Press de banca 100 kg" })).toHaveAttribute("aria-valuenow", "83");
  });

  it("says a neutral metric with a target moves toward or away from it, never that it improved", async () => {
    const r: Report = structuredClone(MONTHLY);
    const bm = r.sections.flatMap((s) => s.subsections).flatMap((s) => s.series).find((s) => s.meta.key === "assessment:body-mass:none")!;
    bm.comparisons[0]!.assessed = { ...bm.comparisons[0]!.assessed, status: "improved", toward_target: true };
    r.summary.changes = [{ ...r.summary.changes[0]!, assessed: bm.comparisons[0]!.assessed }];
    const { user } = setup({}, { 1: r });
    await unfold(user);
    const weight = await screen.findByRole("article", { name: "Peso corporal" });
    expect(within(weight).getByRole("row", { name: /Mes anterior/ })).toHaveTextContent("Hacia tu objetivo · sin dato de fiabilidad");
    expect(screen.getByRole("region", { name: "Cambios" })).toHaveTextContent("Hacia tu objetivo Peso corporal");
    expect(screen.getByRole("region", { name: "Cambios" })).not.toHaveTextContent("Mejora observada");
  });

  it("generates an annual report with accumulated training and yearly trends", async () => {
    const { user, backend } = setup();
    await screen.findByRole("button", { name: /Informe mensual · noviembre/ });
    await user.selectOptions(screen.getByLabelText("Año"), "2026");
    await user.click(screen.getByRole("button", { name: "Generar informe anual" }));
    expect(callsOf(backend, "generate_annual_report")[0]?.args).toMatchObject({ year: 2026, today: TODAY });
    expect(await screen.findByRole("heading", { level: 1, name: "2026" })).toBeInTheDocument();
    expect(screen.getByText(/\(periodo en curso\)/)).toBeInTheDocument();
    await unfold(user);
    const acc = screen.getByRole("region", { name: "2. Entrenamiento acumulado" });
    expect(within(acc).getAllByRole("row")).toHaveLength(13);
    const cmj = screen.getByRole("article", { name: /Salto con contramovimiento/ });
    expect(cmj).toHaveTextContent(/Inicio → final del año \(4 medidas\)/);
    expect(sectionNames().some((n) => n.endsWith("Adherencia semanal"))).toBe(false);
  });

  it("deletes a saved report only after confirmation", async () => {
    const { user, backend } = setup();
    await unfold(user);
    await user.click(screen.getByRole("button", { name: "Borrar informe mensual de noviembre de 2026" }));
    expect(callsOf(backend, "delete_report")).toHaveLength(0);
    await user.click(screen.getByRole("button", { name: "No" }));
    await user.click(screen.getByRole("button", { name: "Borrar informe mensual de noviembre de 2026" }));
    await user.click(screen.getByRole("button", { name: "Sí, borrar" }));
    expect(callsOf(backend, "delete_report")[0]?.args).toMatchObject({ reportId: 1 });
    expect(await screen.findByText(/Aún no has generado ningún informe/)).toBeInTheDocument();
    expect(screen.queryByRole("heading", { level: 1, name: /noviembre/i })).toBeNull();
  });

  it("exports through the Rust save dialog and only learns the file name", async () => {
    let saved: string | null = "body-os-informe-2026-11.pdf";
    const { user, backend } = setup({ export_report: () => ({ saved }) });
    await unfold(user);
    await user.click(await screen.findByRole("button", { name: "Exportar PDF" }));
    expect(callsOf(backend, "export_report")[0]?.args).toEqual({ reportId: 1, format: "pdf" });
    expect(await screen.findByRole("status")).toHaveTextContent("Guardado como body-os-informe-2026-11.pdf.");
    saved = null;
    await user.click(screen.getByRole("button", { name: "Exportar CSV" }));
    await waitFor(() => expect(callsOf(backend, "export_report")).toHaveLength(2));
    expect(callsOf(backend, "export_report")[1]?.args).toEqual({ reportId: 1, format: "csv" });
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("still lets the user open, delete or generate another report when the last one cannot be read", async () => {
    const { user } = setup(
      {
        get_report: (a) => {
          if (a.reportId === 1) throw { kind: "unavailable", message: "No se ha podido leer el informe.", field: null };
          return ANNUAL;
        },
      },
      { 1: { ...MONTHLY, generated_at: "2026-12-01T08:00:00Z" }, 2: { ...ANNUAL, generated_at: "2026-11-01T08:00:00Z" } },
    );
    expect(await screen.findByRole("alert")).toHaveTextContent("No se ha podido leer el informe.");
    expect(screen.getByRole("button", { name: "Generar informe mensual" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Borrar informe mensual de noviembre de 2026" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /Informe anual · 2026/ }));
    expect(await screen.findByRole("heading", { level: 1, name: "2026" })).toBeInTheDocument();
  });

  it("shows backend errors", async () => {
    const { user } = setup({
      generate_monthly_report: () => {
        throw { kind: "validation", message: "Elige un mes entre enero de 2000 y el mes actual.", field: "month" };
      },
    });
    await user.click(await screen.findByRole("button", { name: "Generar informe mensual" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Elige un mes entre enero de 2000 y el mes actual.");
  });
});
