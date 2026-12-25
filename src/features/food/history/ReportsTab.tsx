// Reports of a week or of a month. The screen and the PDF have the same blocks, made in Rust
// from what was logged.
import { useCallback, useState } from "react";
import type { ReportBlock } from "../../../ipc/bindings/food/ReportBlock";
import type { ReportFormat } from "../../../ipc/bindings/food/ReportFormat";
import type { ReportPeriod } from "../../../ipc/bindings/food/ReportPeriod";
import { foodApi } from "../../../ipc/foodApi";
import { Picks, Problem, useAct } from "../../../shared/bits";
import { Saved } from "../../../shared/dataForms";
import { addDays, addMonths, monthStart, weekStart } from "../../../shared/dates";
import { useLoad } from "../../../shared/useLoad";

export function ReportsTab({ today }: { today: string }) {
  const [period, setPeriod] = useState<ReportPeriod>("week");
  const [date, setDate] = useState(today);
  const { data, error } = useLoad(useCallback(() => foodApi.getReport(period, date, today), [period, date, today]));
  const [name, setName] = useState<string | null>(null);
  const save = useAct();
  const startOf = period === "week" ? weekStart : monthStart;
  const move = (n: number) => {
    setName(null);
    setDate(period === "week" ? addDays(date, 7 * n) : addMonths(monthStart(date), n));
  };
  const file = (format: ReportFormat) => void save.act(() => foodApi.saveReport(period, date, format, today), setName);
  return (
    <>
      <div className="find">
        <Picks
          label="De cuánto"
          value={period}
          onChange={(p: ReportPeriod) => {
            setPeriod(p);
            setDate(today);
            setName(null);
          }}
          options={[
            { id: "week", label: "Una semana" },
            { id: "month", label: "Un mes" },
          ]}
        />
        <div className="row">
          <button type="button" className="btn" onClick={() => move(-1)}>
            Anterior
          </button>
          <button type="button" className="btn" disabled={startOf(date) >= startOf(today)} onClick={() => move(1)}>
            Siguiente
          </button>
        </div>
        {data && (
          <div className="row">
            <button type="button" className="btn btn-primary" disabled={save.busy} onClick={() => file("pdf")}>
              Guardar en PDF
            </button>
            <button type="button" className="btn" disabled={save.busy} onClick={() => file("csv")}>
              Guardar en CSV
            </button>
          </div>
        )}
      </div>
      <Problem text={error ?? save.error} />
      <Saved name={name} />
      {!data && !error && <p className="loading">Cargando…</p>}
      {data && (
        <>
          <article className="report">
            {data.blocks.map((b, i) => (
              <Block key={i} block={b} />
            ))}
          </article>
          <p className="muted small">El fichero lleva datos de salud sin cifrar. Guárdalo donde solo lo veas tú.</p>
        </>
      )}
    </>
  );
}

function Block({ block: b }: { block: ReportBlock }) {
  switch (b.kind) {
    case "title":
      return <h2>{b.content}</h2>;
    case "heading":
      return <h3>{b.content}</h3>;
    case "paragraph":
      return <p>{b.content}</p>;
    case "note":
      return <p className="muted small">{b.content}</p>;
    case "spacer":
      return null;
    case "table": {
      const { headers, rows, right } = b.content;
      return (
        <div className="table-scroll">
          <table className="bars-table">
            <thead>
              <tr>
                {headers.map((h, i) => (
                  <th key={i} scope="col" data-right={right[i] || undefined}>
                    {h}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((r, i) => (
                <tr key={i}>
                  {r.map((c, j) => (
                    <td key={j} data-right={right[j] || undefined}>
                      {c}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
    }
  }
}
