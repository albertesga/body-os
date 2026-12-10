import { useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { MonthComparison } from "../../ipc/bindings/MonthComparison";
import { addMonths } from "../../shared/dates";
import {
  BOTH_ESTIMATES_TEXT, EVIDENCE_LABELS, SIDE_LABELS, SOURCE_LABELS, TIMING_DIFFERS_TEXT, VERDICT_TEXT, formatDiff, formatValue,
} from "./labels";

/** Last valid result of each month, per metric, side and source. */
export function MonthCompare(props: { today: string }) {
  const [a, setA] = useState(addMonths(props.today, -1).slice(0, 7));
  const [b, setB] = useState(props.today.slice(0, 7));
  const [data, setData] = useState<MonthComparison>();
  const [error, setError] = useState<string>();
  const run = async () => {
    try {
      setError(undefined);
      setData(await api.compareAssessmentMonths(a, b));
    } catch (e) {
      setError(errorMessage(e));
    }
  };
  return (
    <section aria-label="Comparar meses" className="month-compare">
      <form className="inline-form" onSubmit={(e) => { e.preventDefault(); void run(); }}>
        <div className="field"><label htmlFor="m-a">Mes A</label><input id="m-a" type="month" value={a} onChange={(e) => setA(e.target.value)} /></div>
        <div className="field"><label htmlFor="m-b">Mes B</label><input id="m-b" type="month" value={b} onChange={(e) => setB(e.target.value)} /></div>
        <button type="submit" className="btn btn-primary">Comparar</button>
      </form>
      {error && <p className="banner banner-error" role="alert">{error}</p>}
      {data && (data.rows.length === 0 ? (
        <p className="muted">No hay resultados en esos meses.</p>
      ) : (
        <table className="volume-table">
          <thead>
            <tr>
              <th scope="col">Métrica</th><th scope="col">{data.month_a}</th><th scope="col">{data.month_b}</th>
              <th scope="col">Diferencia</th><th scope="col">Error de medición</th>
            </tr>
          </thead>
          <tbody>
            {data.rows.map((r) => (
              <tr key={`${r.metric_id}-${r.side}-${r.source}`}>
                <th scope="row">
                  {r.metric_name}{SIDE_LABELS[r.side] && ` · ${SIDE_LABELS[r.side]}`}
                  <span className="muted small"> · {EVIDENCE_LABELS[r.evidence_class]} · {SOURCE_LABELS[r.source]}</span>
                </th>
                <td>{r.a ? formatValue(r.a.value, r.display_unit) : "sin dato"}</td>
                <td>{r.b ? formatValue(r.b.value, r.display_unit) : "sin dato"}</td>
                <td>{r.diff !== null ? formatDiff(r.diff, r.display_unit) : "—"}</td>
                <td>
                  {r.diff !== null ? VERDICT_TEXT[r.verdict] : "—"}
                  {r.timing_differs && <span className="warn-text">; {TIMING_DIFFERS_TEXT}</span>}
                  {r.both_estimates && <span>; {BOTH_ESTIMATES_TEXT}</span>}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ))}
    </section>
  );
}
