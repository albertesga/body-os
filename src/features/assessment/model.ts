// One view of a metric for the screens, whether it comes from the catalog or is the
// user's own. Custom metrics are always "personal" and never carry reliability data.
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { MetricDef } from "../../ipc/bindings/MetricDef";
import type { MetricSpec } from "../../ipc/bindings/MetricSpec";
import type { Reliability } from "../../ipc/bindings/Reliability";
import type { Source } from "../../ipc/bindings/Source";

export type MetricView = {
  spec: MetricSpec;
  def: MetricDef | null;
  custom: CustomMetric | null;
  reliability: Reliability[];
  sources: Source[];
  deprecated: boolean;
  archived: boolean;
};

const CUSTOM_RANGE_MAX: Record<MetricSpec["display_unit"], number> = {
  kg: 1000, cm: 10, m: 100000, s: 86400, reps: 10000, bpm: 250, "ml-kg-min": 100, deg: 360, level: 100,
};

export function customSpec(c: CustomMetric): MetricSpec {
  return {
    id: c.id,
    name: c.name,
    category: c.category,
    evidence_class: "personal",
    display_unit: c.display_unit,
    range_si: { min: 0, max: CUSTOM_RANGE_MAX[c.display_unit] },
    direction: c.direction,
    per_side: c.per_side,
    intensity: c.intensity,
    kind: "attempts",
    attempts: { min: 1, max: 5 },
    scoring: "best",
    measurement_sources: ["field", "manual"],
    extras: [],
    version: c.version,
    origin: "custom",
  };
}

export function catalogSpec(d: MetricDef, version: number): MetricSpec {
  return {
    id: d.id,
    name: d.name.es,
    category: d.category,
    evidence_class: d.evidence_class,
    display_unit: d.display_unit,
    range_si: d.range_si,
    direction: d.direction,
    per_side: d.per_side,
    intensity: d.intensity,
    kind: d.kind,
    attempts: d.attempts,
    scoring: d.scoring,
    measurement_sources: d.measurement_sources,
    extras: d.extras,
    version,
    origin: "catalog",
  };
}

export function allMetrics(lib: AssessmentLibrary): MetricView[] {
  const byId = new Map(lib.catalog.sources.map((s) => [s.id, s]));
  const catalog = lib.catalog.metrics.map<MetricView>((d) => ({
    spec: catalogSpec(d, lib.catalog.version),
    def: d,
    custom: null,
    reliability: d.reliability,
    sources: d.sources.map((id) => byId.get(id)).filter((s): s is Source => s !== undefined),
    deprecated: d.deprecated,
    archived: false,
  }));
  const custom = lib.custom.map<MetricView>((c) => ({
    spec: customSpec(c),
    def: null,
    custom: c,
    reliability: [],
    sources: [],
    deprecated: false,
    archived: c.archived,
  }));
  return [...catalog, ...custom];
}

export function isVerified(lib: AssessmentLibrary, sourceId: string): boolean {
  return lib.catalog.sources.some((s) => s.id === sourceId && s.status === "verified");
}
