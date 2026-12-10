import type { DisplayUnit } from "../../ipc/bindings/DisplayUnit";
import type { SideComparison } from "../../ipc/bindings/SideComparison";
import type { Threshold } from "../../ipc/bindings/Threshold";
import { formatNumber } from "../../shared/units";
import {
  POPULATION_NOTE, REFERENCE_LABELS, SIDE_LABELS, SOURCE_LABELS, STAT_LABELS, VERDICT_TEXT, formatDay, formatDiff, formatValue,
} from "./labels";

export function thresholdText(t: Threshold, unit: DisplayUnit): string {
  const mdc = t.relative ? `${formatNumber(Math.round(t.mdc95 * 10) / 10)} %` : formatValue(t.mdc95, unit);
  return `MDC95 ${mdc} (de ${STAT_LABELS[t.statistic]}; ${t.source_id}; ${t.population})`;
}

/** Comparison of one result with last, best and 3/6/12 months ago, per side and source. */
export function ComparisonTable(props: { comparison: SideComparison[]; unit: DisplayUnit; threshold: Threshold | null; estimated: boolean }) {
  const { comparison, unit, threshold } = props;
  if (comparison.length === 0) return null;
  return (
    <section className="comparison" aria-label="Comparación">
      {comparison.map((c) => (
        <table key={`${c.side}-${c.source}`} className="volume-table">
          <caption>
            {SIDE_LABELS[c.side] && `${SIDE_LABELS[c.side]} · `}
            {formatValue(c.value, unit)} · {SOURCE_LABELS[c.source]}
          </caption>
          <thead>
            <tr>
              <th scope="col">Referencia</th>
              <th scope="col">Valor</th>
              <th scope="col">Diferencia</th>
              <th scope="col">Error de medición</th>
            </tr>
          </thead>
          <tbody>
            {c.references.map((r) => (
              <tr key={r.kind}>
                <th scope="row">{REFERENCE_LABELS[r.kind]}</th>
                <td>{r.point ? `${formatValue(r.point.value, unit)} · ${formatDay(r.point.performed_on)}` : "sin dato"}</td>
                <td>
                  {r.diff !== null ? formatDiff(r.diff, unit) : "—"}
                  {r.diff_pct !== null && ` (${formatNumber(Math.round(r.diff_pct * 10) / 10)} %)`}
                </td>
                <td>{r.point ? VERDICT_TEXT[r.verdict] : "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ))}
      <p className="muted small">
        {threshold ? `${thresholdText(threshold, unit)}. ${POPULATION_NOTE}` : "Sin dato de fiabilidad verificado para esta prueba."}
        {props.estimated && " Valores estimados: compáralos con cautela."}
      </p>
    </section>
  );
}
