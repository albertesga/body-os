import { useState } from "react";
import type { ColumnInfo } from "../../ipc/bindings/ColumnInfo";
import type { ColumnMap } from "../../ipc/bindings/ColumnMap";
import type { Decimal } from "../../ipc/bindings/Decimal";
import type { HrvMethod } from "../../ipc/bindings/HrvMethod";
import type { Kind } from "../../ipc/bindings/Kind";
import type { Mapping } from "../../ipc/bindings/Mapping";
import { KIND_LABEL, MAPPABLE, UNITS } from "./labels";

type Row = { kind: Kind | ""; unit: string; hrv: HrvMethod | "" };

function initial(columns: ColumnInfo[], m: Mapping | null): Record<string, Row> {
  const rows: Record<string, Row> = {};
  for (const c of columns) rows[c.name] = { kind: "", unit: "", hrv: "" };
  for (const c of m?.columns ?? []) rows[c.column] = { kind: c.kind, unit: c.unit, hrv: c.hrv_method ?? "" };
  return rows;
}

/**
 * Column mapping of a table file. Nothing is guessed silently: the user sees which column is
 * the date, which columns become which kind of data and in which unit, and can change it.
 */
export function MappingEditor(props: { columns: ColumnInfo[]; mapping: Mapping | null; defaultSource: string; suggested: boolean; busy: boolean; onApply: (m: Mapping) => void }) {
  const { columns } = props;
  const [ts, setTs] = useState(props.mapping?.timestamp_column ?? "");
  const [offsetH, setOffsetH] = useState(String((props.mapping?.timezone_offset_min ?? -new Date().getTimezoneOffset()) / 60));
  const [decimal, setDecimal] = useState<Decimal>(props.mapping?.decimal ?? "dot");
  const [source, setSource] = useState(props.mapping?.source_name ?? props.defaultSource);
  const [rows, setRows] = useState(() => initial(columns, props.mapping));

  const set = (name: string, patch: Partial<Row>) => setRows((r) => ({ ...r, [name]: { ...r[name]!, ...patch } }));
  const chosen = columns.filter((c) => rows[c.name]?.kind && c.name !== ts);
  const missingHrv = chosen.some((c) => rows[c.name]!.kind === "hrv" && !rows[c.name]!.hrv);
  const offsetMin = Math.round(Number(offsetH) * 60);
  const valid = ts !== "" && chosen.length > 0 && !missingHrv && Number.isFinite(offsetMin) && Math.abs(offsetMin) <= 14 * 60 && source.trim() !== "";

  function apply() {
    const cols: ColumnMap[] = chosen.map((c) => {
      const r = rows[c.name]!;
      const kind = r.kind as Kind;
      return { column: c.name, kind, unit: r.unit || UNITS[kind][0]!, hrv_method: kind === "hrv" ? (r.hrv as HrvMethod) : null };
    });
    props.onApply({ timestamp_column: ts, timezone_offset_min: offsetMin, decimal, source_name: source.trim(), columns: cols });
  }

  return (
    <section className="imp-map" aria-label="Asignar columnas">
      <p className="small muted">
        {props.suggested
          ? "He propuesto esta asignación a partir de los nombres de las columnas. Revísala: no se importa nada hasta que confirmes."
          : "Indica qué columna es la fecha y qué datos contiene cada columna."}
      </p>
      <div className="row-fields">
        <div className="field">
          <label htmlFor="imp-ts">Columna de fecha y hora</label>
          <select id="imp-ts" value={ts} onChange={(e) => setTs(e.target.value)}>
            <option value="">Elige…</option>
            {columns.map((c) => (
              <option key={c.name} value={c.name}>
                {c.name}
              </option>
            ))}
          </select>
        </div>
        <div className="field">
          <label htmlFor="imp-off">Zona horaria de las fechas sin zona (horas respecto a UTC)</label>
          <input id="imp-off" type="number" step="0.5" min="-14" max="14" value={offsetH} onChange={(e) => setOffsetH(e.target.value)} />
        </div>
        <div className="field">
          <label htmlFor="imp-dec">Separador decimal</label>
          <select id="imp-dec" value={decimal} onChange={(e) => setDecimal(e.target.value as Decimal)}>
            <option value="dot">Punto (80.5)</option>
            <option value="comma">Coma (80,5)</option>
          </select>
        </div>
        <div className="field">
          <label htmlFor="imp-src">Nombre del origen</label>
          <input id="imp-src" type="text" maxLength={120} value={source} onChange={(e) => setSource(e.target.value)} />
        </div>
      </div>
      <table className="imp-table">
        <caption className="sr-only">Columnas del archivo</caption>
        <thead>
          <tr>
            <th scope="col">Columna</th>
            <th scope="col">Ejemplos</th>
            <th scope="col">Contiene</th>
            <th scope="col">Unidad</th>
          </tr>
        </thead>
        <tbody>
          {columns.map((c) => {
            const r = rows[c.name]!;
            const isTs = c.name === ts;
            return (
              <tr key={c.name}>
                <th scope="row">{c.name}</th>
                <td className="muted small">{c.examples.join(" · ")}</td>
                <td>
                  {isTs ? (
                    <span className="small">Fecha y hora</span>
                  ) : (
                    <select
                      aria-label={`Contenido de ${c.name}`}
                      value={r.kind}
                      onChange={(e) => {
                        const kind = e.target.value as Kind | "";
                        set(c.name, { kind, unit: kind ? UNITS[kind][0]! : "", hrv: "" });
                      }}
                    >
                      <option value="">No importar</option>
                      {MAPPABLE.map((k) => (
                        <option key={k} value={k}>
                          {KIND_LABEL[k]}
                        </option>
                      ))}
                    </select>
                  )}
                  {r.kind === "hrv" && !isTs && (
                    <select aria-label={`Método de HRV de ${c.name}`} value={r.hrv} onChange={(e) => set(c.name, { hrv: e.target.value as HrvMethod })}>
                      <option value="">Método…</option>
                      <option value="sdnn">SDNN</option>
                      <option value="rmssd">RMSSD</option>
                    </select>
                  )}
                </td>
                <td>
                  {r.kind && !isTs ? (
                    <select aria-label={`Unidad de ${c.name}`} value={r.unit} onChange={(e) => set(c.name, { unit: e.target.value })}>
                      {UNITS[r.kind].map((u) => (
                        <option key={u} value={u}>
                          {u}
                        </option>
                      ))}
                    </select>
                  ) : null}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      {missingHrv && <p className="field-error">La HRV de SDNN y la de RMSSD no se comparan entre sí: indica cuál es.</p>}
      <button type="button" className="btn btn-primary" disabled={!valid || props.busy} onClick={apply}>
        Aplicar asignación
      </button>
    </section>
  );
}
