import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ComparisonMetric } from "../../ipc/bindings/ComparisonMetric";
import type { ComparisonView } from "../../ipc/bindings/ComparisonView";
import { formatNumber } from "../../shared/units";
import { formatDay } from "../assessment/labels";

const METRICS: { id: ComparisonMetric; label: string; digits: number }[] = [
  { id: "body_mass", label: "Peso corporal", digits: 1 },
  { id: "resting_heart_rate", label: "Frecuencia cardíaca en reposo", digits: 0 },
  { id: "vo2max_estimate", label: "VO2max (estimación del dispositivo)", digits: 1 },
];

/**
 * Manual measurements next to imported ones. Both keep their origin; neither is declared
 * "the right one" and they are never merged into a single value.
 */
export function ComparePanel(props: { refreshKey: number }) {
  const [metric, setMetric] = useState<ComparisonMetric>("body_mass");
  const [loaded, setLoaded] = useState<{ metric: ComparisonMetric; view: ComparisonView }>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    let live = true;
    api.getImportedComparison(metric).then(
      (view) => live && setLoaded({ metric, view }),
      (e) => live && setError(errorMessage(e)),
    );
    return () => {
      live = false;
    };
  }, [metric, props.refreshKey]);
  // A stale view of another metric is never shown while the new one loads.
  const view = loaded?.metric === metric ? loaded.view : undefined;
  const m = METRICS.find((x) => x.id === metric)!;
  const fmt = (v: number) => formatNumber(Math.round(v * 10 ** m.digits) / 10 ** m.digits);
  const signed = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${fmt(Math.abs(v))}`;
  return (
    <section className="imp-step" aria-label="Comparar con tus mediciones">
      <h2>Importado frente a manual</h2>
      <div className="field">
        <label htmlFor="imp-metric">Métrica</label>
        <select id="imp-metric" value={metric} onChange={(e) => setMetric(e.target.value as ComparisonMetric)}>
          {METRICS.map((x) => (
            <option key={x.id} value={x.id}>
              {x.label}
            </option>
          ))}
        </select>
      </div>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!view ? (
        <p className="loading">Cargando…</p>
      ) : (
        <>
          {view.notes.map((t) => (
            <p key={t} className="small muted">
              {t}
            </p>
          ))}
          {view.pairs.length === 0 ? (
            <p className="muted">No hay valores manuales e importados con menos de {view.max_days_apart} días de diferencia.</p>
          ) : (
            <table className="imp-table">
              <caption className="sr-only">Pares de valores manual e importado</caption>
              <thead>
                <tr>
                  <th scope="col">Manual</th>
                  <th scope="col">Importado</th>
                  <th scope="col">Origen</th>
                  <th scope="col">Diferencia (importado − manual)</th>
                </tr>
              </thead>
              <tbody>
                {view.pairs.map((p, i) => (
                  <tr key={i}>
                    <td>
                      {fmt(p.manual_value)} {view.unit} · {formatDay(p.manual_day)}
                    </td>
                    <td>
                      {fmt(p.imported_value)} {view.unit} · {formatDay(p.imported_day)}
                      {p.days_apart !== 0 && <span className="muted small"> ({Math.abs(p.days_apart)} {Math.abs(p.days_apart) === 1 ? "día" : "días"} {p.days_apart > 0 ? "después" : "antes"})</span>}
                    </td>
                    <td>{p.imported_source}</td>
                    <td>
                      {signed(p.difference)} {view.unit}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
          <p className="small muted">
            Sin pareja: {view.manual_only.length} {view.manual_only.length === 1 ? "valor manual" : "valores manuales"} y {view.imported_only.length}{" "}
            {view.imported_only.length === 1 ? "valor importado" : "valores importados"}. Una diferencia no indica cuál de los dos es el correcto: cada dispositivo y cada
            método miden a su manera.
          </p>
        </>
      )}
    </section>
  );
}
