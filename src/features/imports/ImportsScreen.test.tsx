import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import type { BatchMeta } from "../../ipc/bindings/BatchMeta";
import type { ComparisonView } from "../../ipc/bindings/ComparisonView";
import type { DuplicateReport } from "../../ipc/bindings/DuplicateReport";
import type { ImportAnalysis } from "../../ipc/bindings/ImportAnalysis";
import { CALENDAR_SOURCE, mockCalendarState } from "../../test/calendarFixtures";
import { mockBackend } from "../../test/fixtures";
import { ANALYSIS, BATCH, DUPS_CLEAN, INTEGRATIONS, NIGHT, RESULT, SLEEP_BATCH } from "../../test/importsFixtures";
import { ImportsScreen } from "./ImportsScreen";

type Handler = (a: Record<string, unknown>) => unknown;

function setup(extra: Record<string, Handler> = {}) {
  const user = userEvent.setup();
  const backend = mockBackend(
    {},
    {
      pick_import_file: () => ANALYSIS,
      check_import_duplicates: () => DUPS_CLEAN,
      confirm_import: () => RESULT,
      cancel_import: () => null,
      list_import_batches: () => [BATCH],
      list_integrations: () => [],
      ...extra,
    },
  );
  render(<ImportsScreen today="2026-12-10" onSync={() => {}} />);
  return { user, backend };
}

const calls = (b: ReturnType<typeof setup>["backend"], cmd: string) => b.calls.filter((c) => c.cmd === cmd);

describe("ImportsScreen", () => {
  it("shows the analysis, marks nothing beforehand and imports only what was consented", async () => {
    const { user, backend } = setup();
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    expect(await screen.findByRole("heading", { name: "Revisar «datos.csv»" })).toBeInTheDocument();
    // Provenance of the file and a preview before anything is stored.
    expect(screen.getByText("Huella SHA-256")).toBeInTheDocument();
    expect(screen.getByText("80,5 kg")).toBeInTheDocument();
    expect(screen.getByText(/1 × valor fuera de un rango plausible/)).toBeInTheDocument();
    const boxes = screen.getAllByRole("checkbox");
    expect(boxes).toHaveLength(2);
    for (const b of boxes) expect(b).not.toBeChecked();
    const go = screen.getByRole("button", { name: "Importar lo marcado" });
    expect(go).toBeDisabled();
    expect(calls(backend, "confirm_import")).toHaveLength(0);
    await user.click(screen.getByRole("checkbox", { name: /Peso corporal/ }));
    expect(go).toBeEnabled();
    await user.click(go);
    expect(calls(backend, "confirm_import")[0]?.args).toEqual({ token: "tok1", input: { kinds: ["body_mass"], include_probable: [] } });
    expect(await screen.findByRole("status")).toHaveTextContent("2 datos guardados");
    expect(screen.getByText(/2 nuevos/)).toBeInTheDocument();
  });

  it("keeps the health notice visible on every tab", async () => {
    const { user } = setup({ get_imported_comparison: () => ({ metric: "body_mass", unit: "kg", max_days_apart: 3, pairs: [], manual_only: [], imported_only: [], notes: [] }) });
    const notice = /No diagnostica ni sustituye a un profesional de la salud; ante síntomas, consulta a uno/;
    expect(screen.getByRole("note")).toHaveTextContent(notice);
    await user.click(screen.getByRole("tab", { name: "Lotes y procedencia" }));
    expect(screen.getByRole("note")).toHaveTextContent(notice);
    await user.click(screen.getByRole("tab", { name: "Comparar" }));
    expect(screen.getByRole("note")).toHaveTextContent(notice);
    await user.click(screen.getByRole("tab", { name: "Fuentes" }));
    expect(screen.getByRole("note")).toHaveTextContent(notice);
  });

  it("does nothing when the file dialog is cancelled", async () => {
    const { user, backend } = setup({ pick_import_file: () => null });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    await waitFor(() => expect(calls(backend, "pick_import_file")).toHaveLength(1));
    expect(screen.getByRole("heading", { name: "Importar un archivo" })).toBeInTheDocument();
  });

  it("shows typed errors from the backend", async () => {
    const { user } = setup({
      pick_import_file: () => {
        throw { kind: "validation", field: "file", message: "el archivo está dañado o incompleto" };
      },
    });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("el archivo está dañado o incompleto");
  });

  it("asks for the column mapping when the file is not recognised and sends the user's choice", async () => {
    const unmapped: ImportAnalysis = { ...ANALYSIS, needs_mapping: true, mapping: null, mapping_suggested: false, kinds: [], preview: [], rejects: [] };
    const { user, backend } = setup({ pick_import_file: () => unmapped, set_import_mapping: () => ANALYSIS });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    const apply = await screen.findByRole("button", { name: "Aplicar asignación" });
    expect(apply).toBeDisabled();
    await user.selectOptions(screen.getByLabelText("Columna de fecha y hora"), "Fecha");
    await user.selectOptions(screen.getByLabelText("Contenido de Peso (kg)"), "body_mass");
    await user.selectOptions(screen.getByLabelText("Unidad de Peso (kg)"), "lb");
    await user.clear(screen.getByLabelText("Nombre del origen"));
    await user.type(screen.getByLabelText("Nombre del origen"), "Mi báscula");
    await user.click(apply);
    const sent = calls(backend, "set_import_mapping")[0]!.args as { token: string; mapping: { columns: unknown[]; source_name: string; timestamp_column: string } };
    expect(sent.token).toBe("tok1");
    expect(sent.mapping.timestamp_column).toBe("Fecha");
    expect(sent.mapping.source_name).toBe("Mi báscula");
    expect(sent.mapping.columns).toEqual([{ column: "Peso (kg)", kind: "body_mass", unit: "lb", hrv_method: null }]);
    expect(await screen.findByRole("heading", { name: "Revisar «datos.csv»" })).toBeInTheDocument();
  });

  it("requires the HRV method and never mixes SDNN with RMSSD", async () => {
    const unmapped: ImportAnalysis = { ...ANALYSIS, needs_mapping: true, mapping: null, mapping_suggested: false, kinds: [], preview: [] };
    const { user } = setup({ pick_import_file: () => unmapped });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    await user.selectOptions(await screen.findByLabelText("Columna de fecha y hora"), "Fecha");
    await user.selectOptions(screen.getByLabelText("Contenido de Pasos"), "hrv");
    expect(screen.getByRole("button", { name: "Aplicar asignación" })).toBeDisabled();
    expect(screen.getByText(/no se comparan entre sí/)).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Método de HRV de Pasos"), "rmssd");
    expect(screen.getByRole("button", { name: "Aplicar asignación" })).toBeEnabled();
  });

  it("explains conflicts (the original stays) and leaves probable duplicates out unless chosen", async () => {
    const dups: DuplicateReport = {
      per_kind: [
        { kind: "body_mass", new: 0, exact: 1, conflicts: 1 },
        { kind: "activity", new: 1, exact: 0, conflicts: 0 },
      ],
      conflict_examples: [{ kind: "body_mass", when: "2026-03-01T07:00:00Z", existing: 80.5, incoming: 99.9 }],
      probable: [
        { index: 0, sport: "running", start_utc: "2026-03-01T06:00:40Z", duration_s: 1818, source_name: "Strava", other_start_utc: "2026-03-01T06:00:00Z", other_duration_s: 1800, other_source_name: "Garmin" },
      ],
    };
    const a: ImportAnalysis = { ...ANALYSIS, kinds: [...ANALYSIS.kinds, { kind: "activity", rows: 1, records: 1, daily: false }] };
    const { user, backend } = setup({ pick_import_file: () => a, check_import_duplicates: () => dups });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    expect(await screen.findByText(/No se sobrescribe nada/)).toBeInTheDocument();
    expect(screen.getByText(/tienes 80,5 kg, el archivo trae 99,9 kg/)).toBeInTheDocument();
    const probable = screen.getByRole("checkbox", { name: /Importar también: running/ });
    expect(probable).not.toBeChecked();
    await user.click(screen.getByRole("checkbox", { name: /Actividades/ }));
    await user.click(probable);
    await user.click(screen.getByRole("button", { name: "Importar lo marcado" }));
    expect(calls(backend, "confirm_import")[0]?.args).toMatchObject({ input: { kinds: ["activity"], include_probable: [0] } });
  });

  it("lists batches with provenance and deletes one only after confirmation", async () => {
    let list: BatchMeta[] = [BATCH];
    const { user, backend } = setup({
      list_import_batches: () => list,
      delete_import_batch: () => {
        list = [{ ...BATCH, deleted_at: "2026-12-10T13:00:00Z", live_rows: 0 }];
        return true;
      },
    });
    await user.click(screen.getByRole("tab", { name: "Lotes y procedencia" }));
    const item = await screen.findByRole("listitem");
    expect(item).toHaveTextContent("datos.csv");
    expect(item).toHaveTextContent("origen «Mi báscula»");
    expect(item).toHaveTextContent("SHA-256 cdcdcdcdcdcdcdcd");
    await user.click(within(item).getByRole("button", { name: "Borrar el lote datos.csv" }));
    expect(within(item).getByText(/Tus mediciones y entrenamientos propios no se tocan/)).toBeInTheDocument();
    expect(calls(backend, "delete_import_batch")).toHaveLength(0);
    await user.click(within(item).getByRole("button", { name: "Sí, borrar lote" }));
    expect(calls(backend, "delete_import_batch")[0]?.args).toEqual({ batchId: 3 });
    expect(await screen.findByText(/borrado/)).toBeInTheDocument();
    // The batch record stays as history.
    expect(screen.getByText("datos.csv")).toBeInTheDocument();
  });

  it("shows manual and imported values side by side without choosing a winner", async () => {
    const view: ComparisonView = {
      metric: "body_mass",
      unit: "kg",
      max_days_apart: 3,
      pairs: [{ manual_day: "2026-03-01", manual_value: 80.2, imported_day: "2026-03-01", imported_value: 80.5, imported_source: "Mi báscula", batch_id: 3, difference: 0.3, days_apart: 0 }],
      manual_only: [{ day: "2026-03-20", value: 79, source: "" }],
      imported_only: [],
      notes: ["Se emparejan valores con hasta 3 días de diferencia. Cada valor conserva su origen; no se combinan."],
    };
    const { user, backend } = setup({ get_imported_comparison: () => view });
    await user.click(screen.getByRole("tab", { name: "Comparar" }));
    const row = await screen.findByRole("row", { name: /Mi báscula/ });
    expect(row).toHaveTextContent("80,2 kg");
    expect(row).toHaveTextContent("80,5 kg");
    expect(row).toHaveTextContent("+0,3 kg");
    expect(calls(backend, "get_imported_comparison")[0]?.args).toEqual({ metric: "body_mass" });
    expect(screen.getByText(/no indica cuál de los dos es el correcto/)).toBeInTheDocument();
    expect(document.body.textContent).not.toMatch(/puntuaci|score|mejor|peor/i);
    await user.selectOptions(screen.getByLabelText("Métrica"), "vo2max_estimate");
    await waitFor(() => expect(calls(backend, "get_imported_comparison")[1]?.args).toEqual({ metric: "vo2max_estimate" }));
  });

  it("offers sleep as its own unchecked choice with a non-judging note", async () => {
    const a: ImportAnalysis = {
      ...ANALYSIS,
      adapter_id: "apple_health_export",
      kinds: [
        { kind: "body_mass", rows: 1, records: 1, daily: false },
        { kind: "sleep", rows: 30, records: 30, daily: false },
      ],
    };
    const { user, backend } = setup({ pick_import_file: () => a });
    await user.click(screen.getByRole("button", { name: "Elegir archivo…" }));
    const box = await screen.findByRole("checkbox", { name: /Sueño/ });
    expect(box).not.toBeChecked();
    expect(screen.getByText(/No diagnostican; ante problemas de sueño consulta a un profesional/)).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: /Peso corporal/ }));
    await user.click(screen.getByRole("button", { name: "Importar lo marcado" }));
    expect(calls(backend, "confirm_import")[0]?.args).toMatchObject({ input: { kinds: ["body_mass"] } });
  });

  it("shows imported nights without scores or judgement", async () => {
    const { user } = setup({
      list_import_batches: () => [SLEEP_BATCH],
      get_imported_series: () => ({ kind: "body_mass", unit: "kg", daily: false, points: [] }),
      list_imported_activities: () => [],
      list_imported_sleep: () => [NIGHT],
    });
    await user.click(screen.getByRole("tab", { name: "Lotes y procedencia" }));
    await user.click(await screen.findByRole("button", { name: "Ver datos" }));
    const table = await screen.findByRole("region", { name: "Sueño" });
    expect(within(table).getByText("7 h 30 min")).toBeInTheDocument();
    expect(table).toHaveTextContent("ligero/intermedio 4 h 00 min · profundo 1 h 30 min · REM 2 h 00 min");
    expect(table).toHaveTextContent("Apple Watch");
    expect(table.textContent).not.toMatch(/puntuaci|score|buen|mal |calidad|insuficiente|recomendad/i);
  });

  it("offers to connect only in the calendar of the Mac", async () => {
    const { user } = setup({ list_integrations: () => [CALENDAR_SOURCE, ...INTEGRATIONS], ...mockCalendarState().handlers });
    await user.click(screen.getByRole("tab", { name: "Fuentes" }));
    const connect = await screen.findAllByRole("button", { name: /conectar/i });
    expect(connect).toHaveLength(1);
    expect(connect[0]!.closest("li")).toHaveTextContent("Calendario del Mac");
  });

  it("explains why the calendar is not there outside a Mac", async () => {
    const off = { ...CALENDAR_SOURCE, status: "not_available" as const, status_reason: "Solo funciona en un Mac con macOS 14 o posterior." };
    const { user } = setup({ list_integrations: () => [off] });
    await user.click(screen.getByRole("tab", { name: "Fuentes" }));
    expect(await screen.findByText(off.status_reason)).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /conectar/i })).toBeNull();
  });

  it("lists every source in the Fuentes tab with its status, permissions and no connect buttons", async () => {
    const { user } = setup({ list_integrations: () => INTEGRATIONS });
    await user.click(screen.getByRole("tab", { name: "Fuentes" }));
    const cards = (await screen.findAllByRole("heading", { level: 3 })).map((h) => h.closest("li")!);
    expect(cards).toHaveLength(2);
    const apple = cards[0]!;
    expect(apple).toHaveTextContent("Disponible");
    expect(apple).toHaveTextContent("Exportar todos los datos de salud");
    expect(apple).toHaveTextContent("Sincronización");
    expect(apple).toHaveTextContent("Desactivada");
    expect(cards[1]).toHaveTextContent("No disponible");
    expect(cards[1]).toHaveTextContent("HealthKit no tiene almacén en macOS");
    expect(screen.queryByRole("button", { name: /conectar|iniciar sesión|autorizar/i })).toBeNull();
    // From a source you go to the import tab.
    await user.click(within(apple).getByRole("button", { name: /Importar archivo/ }));
    expect(screen.getByRole("heading", { name: "Importar un archivo" })).toBeInTheDocument();
  });
});
