import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { EvidenceClass } from "../../ipc/bindings/EvidenceClass";
import type { Measurement } from "../../ipc/bindings/Measurement";
import type { SideComparison } from "../../ipc/bindings/SideComparison";
import type { Source } from "../../ipc/bindings/Source";
import type { Threshold } from "../../ipc/bindings/Threshold";
import { formatNumber } from "../../shared/units";
import {
  BOTH_ESTIMATES_TEXT, EVIDENCE_LABELS, POPULATION_NOTE, REFERENCE_LABELS, SIDE_LABELS, SOURCE_LABELS, STAT_LABELS,
  TIMING_DIFFERS_TEXT, VERDICT_TEXT, conditionsText, formatDay, formatDiff, formatValue, shortCitation,
} from "./labels";

export function thresholdText(t: Threshold, unit: DisplayUnit, sources: Source[]): string {
  const mdc = t.relative ? `${formatNumber(Math.round(t.mdc95 * 10) / 10)} %` : formatValue(t.mdc95, unit);
  const origin = t.statistic === "mdc95" ? "publicado" : `derivado de ${STAT_LABELS[t.statistic]}`;
  return `MDC95 ${mdc} (${origin}; ${shortCitation(sources, t.source_id)}; ${t.population})`;
}

/**
 * Comparison of one result with last, best and 3/6/12 months ago, per side and source,
 * with the conditions of each compared result.
 */
export function ComparisonTable(props: {
  comparison: SideComparison[];
  unit: DisplayUnit;
  threshold: Threshold | null;
  evidenceClass: EvidenceClass;
  sources: Source[];
  /** The compared result and the history, to show conditions. */
  current: Measurement | null;
  measurements: Measurement[];
}) {
  const { comparison, unit, threshold } = props;
  if (comparison.length === 0) return null;
  const byId = new Map(props.measurements.map((m) => [String(m.id), m]));
  return (
    <section className="comparison" aria-label="Comparación">
      {props.current && <p className="muted small">Condiciones de este resultado: {conditionsText(props.current)}</p>}
      {comparison.map((c) => (
        <table key={`${c.side}-${c.source}`} className="volume-table">
          <caption>
            {SIDE_LABELS[c.side] && `${SIDE_LABELS[c.side]} · `}
            {formatValue(c.value, unit)} · {SOURCE_LABELS[c.source]} · {EVIDENCE_LABELS[props.evidenceClass]}
          </caption>
          <thead>
            <tr>
              <th scope="col">Referencia</th>
              <th scope="col">Valor</th>
              <th scope="col">Diferencia</th>
              <th scope="col">Error de medición</th>
              <th scope="col">Condiciones</th>
            </tr>
          </thead>
          <tbody>
            {c.references.map((r) => {
              const ref = r.point ? byId.get(r.point.group_id) : undefined;
              return (
                <tr key={r.kind}>
                  <th scope="row">{REFERENCE_LABELS[r.kind]}</th>
                  <td>{r.point ? `${formatValue(r.point.value, unit)} · ${formatDay(r.point.performed_on)}` : "sin dato"}</td>
                  <td>
                    {r.diff !== null ? formatDiff(r.diff, unit) : "—"}
                    {r.diff_pct !== null && ` (${formatNumber(Math.round(r.diff_pct * 10) / 10)} %)`}
                  </td>
                  <td>
                    {r.point ? VERDICT_TEXT[r.verdict] : "—"}
                    {r.timing_differs && <span className="warn-text">; {TIMING_DIFFERS_TEXT}</span>}
                    {r.both_estimates && <span>; {BOTH_ESTIMATES_TEXT}</span>}
                  </td>
                  <td className="small">{ref ? conditionsText(ref) : "—"}</td>
                </tr>
              );
            })}
          </tbody>
        </table>
      ))}
      <p className="muted small">
        {threshold ? `${thresholdText(threshold, unit, props.sources)}. ${POPULATION_NOTE}` : "Sin dato de fiabilidad verificado para esta prueba."}
      </p>
    </section>
  );
}
