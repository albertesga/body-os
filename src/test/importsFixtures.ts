import type { BatchMeta } from "../ipc/bindings/BatchMeta";
import type { DuplicateReport } from "../ipc/bindings/DuplicateReport";
import type { ImportAnalysis } from "../ipc/bindings/ImportAnalysis";
import type { ImportResult } from "../ipc/bindings/ImportResult";
import type { IntegrationInfo } from "../ipc/bindings/IntegrationInfo";
import type { SleepNightView } from "../ipc/bindings/SleepNightView";

export const ANALYSIS: ImportAnalysis = {
  token: "tok1",
  adapter_id: "csv",
  adapter_label: "CSV",
  file_name: "datos.csv",
  size_bytes: 2048,
  sha256: "ab".repeat(32),
  source_name: "datos",
  needs_mapping: false,
  mapping_suggested: true,
  mapping: {
    timestamp_column: "Fecha",
    timezone_offset_min: 60,
    decimal: "dot",
    source_name: "datos",
    columns: [
      { column: "Peso (kg)", kind: "body_mass", unit: "kg", hrv_method: null },
      { column: "Pasos", kind: "steps", unit: "count", hrv_method: null },
    ],
  },
  columns: [
    { name: "Fecha", examples: ["2026-03-01 08:00:00"] },
    { name: "Peso (kg)", examples: ["80.5", "80.1"] },
    { name: "Pasos", examples: ["3000"] },
  ],
  kinds: [
    { kind: "body_mass", rows: 2n, records: 2n, daily: false },
    { kind: "steps", rows: 1n, records: 2n, daily: true },
  ],
  records_read: 4n as unknown as number,
  first_at: "2026-03-01T07:00:00Z",
  last_at: "2026-03-02T07:00:00Z",
  preview: [
    { kind: "body_mass", when_utc: "2026-03-01T07:00:00Z", value: "80,5 kg", source_name: "datos" },
    { kind: "steps", when_utc: "2026-03-01T00:00:00Z", value: "7.000 pasos", source_name: "datos" },
  ],
  rejects: [{ reason: "out_of_range", count: 1n, first_at: [4n] }],
  notices: [],
};

export const DUPS_CLEAN: DuplicateReport = {
  per_kind: [
    { kind: "body_mass", new: 2n, exact: 0n, conflicts: 0n },
    { kind: "steps", new: 1n, exact: 0n, conflicts: 0n },
  ],
  conflict_examples: [],
  probable: [],
};

export const RESULT: ImportResult = {
  batch_id: 3,
  per_kind: [{ kind: "body_mass", inserted: 2n, exact: 0n, conflicts: 0n, probable_skipped: 0n, not_consented: 0n }],
  conflict_examples: [],
  rejects: [],
};

export const BATCH: BatchMeta = {
  id: 3,
  adapter_id: "csv",
  file_name: "datos.csv",
  sha256: "cd".repeat(32),
  size_bytes: 2048,
  source_name: "Mi báscula",
  consent: ["body_mass"],
  inserted: { body_mass: 2 },
  imported_at: "2026-12-10T12:00:00Z",
  first_at: "2026-03-01T07:00:00Z",
  last_at: "2026-03-02T07:00:00Z",
  deleted_at: null,
  live_rows: 2,
};

export const NIGHT: SleepNightView = {
  batch_id: 4,
  local_day: "2026-03-02",
  source_name: "Apple Watch",
  in_bed_s: 29400,
  asleep_s: 27000,
  core_s: 14400,
  deep_s: 5400,
  rem_s: 7200,
  unspecified_s: 0,
  awake_s: 1200,
  sessions: 1,
};

export const SLEEP_BATCH: BatchMeta = {
  id: 4,
  adapter_id: "apple_health_export",
  file_name: "export.zip",
  sha256: "ef".repeat(32),
  size_bytes: 5e8,
  source_name: "Apple Health",
  consent: ["body_mass", "sleep"],
  inserted: { body_mass: 1, sleep: 1 },
  imported_at: "2026-12-11T10:00:00Z",
  first_at: "2026-03-02T00:00:00Z",
  last_at: "2026-03-02T07:00:00Z",
  deleted_at: null,
  live_rows: 2,
};

export const INTEGRATIONS: IntegrationInfo[] = [
  {
    id: "apple_health_export",
    name: "Archivo Apple Health (exportación)",
    source: "App Salud del iPhone: Exportar todos los datos de salud (export.zip)",
    data_types: ["Pasos", "Sueño"],
    status: "available",
    status_reason: null,
    method: "file",
    last_import: "2026-12-11T10:00:00Z",
    last_error: null,
    sync: "off",
    permissions: ["Lee solo el archivo que eliges cada vez", "Sin red"],
    config: ["En el iPhone: Salud, tu foto, «Exportar todos los datos de salud»."],
  },
  {
    id: "healthkit_direct",
    name: "Apple Health y Apple Watch (conexión directa)",
    source: "HealthKit",
    data_types: [],
    status: "not_available",
    status_reason: "HealthKit no tiene almacén en macOS.",
    method: "companion_app",
    last_import: null,
    last_error: null,
    sync: "off",
    permissions: ["Ninguno concedido"],
    config: [],
  },
];
