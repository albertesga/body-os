import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ExportFormat } from "../../ipc/bindings/ExportFormat";
import type { Report } from "../../ipc/bindings/Report";
import type { ReportMeta } from "../../ipc/bindings/ReportMeta";
import { formatDay } from "../assessment/labels";
import { instantText } from "../goals/labels";
import { periodLabel } from "./labels";
import { ReportView } from "./ReportView";
import { EmptyState } from "../../app/EmptyState";

const FORMATS: { id: ExportFormat; label: string }[] = [
  { id: "pdf", label: "PDF" },
  { id: "csv", label: "CSV" },
  { id: "json", label: "JSON" },
];

const kindLabel = (m: Pick<ReportMeta, "kind">) => (m.kind === "monthly" ? "Informe mensual" : "Informe anual");

/** Previous month of `today` (`YYYY-MM`): the usual report to generate. */
function previousMonth(today: string): string {
  const [y, m] = today.split("-").map(Number);
  const d = new Date(y ?? 2000, (m ?? 1) - 2, 1);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
}

function ReportRow(props: { m: ReportMeta; open: boolean; onOpen: () => void; onDelete: () => Promise<void> }) {
  const [confirm, setConfirm] = useState(false);
  const { m } = props;
  return (
    <li className="report-row" data-open={props.open || undefined}>
      <button type="button" className="report-row-main" onClick={props.onOpen} aria-current={props.open || undefined}>
        <strong>
          {kindLabel(m)} · {periodLabel(m.period)}
        </strong>
        <span className="muted small">Generado {instantText(m.generated_at)}</span>
      </button>
      {confirm ? (
        <span className="row">
          <span className="small">¿Borrar este informe guardado?</span>
          <button type="button" className="btn btn-ghost small" onClick={() => void props.onDelete()}>
            Sí, borrar
          </button>
          <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(false)}>
            No
          </button>
        </span>
      ) : (
        <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(true)} aria-label={`Borrar ${kindLabel(m).toLowerCase()} de ${periodLabel(m.period)}`}>
          Borrar
        </button>
      )}
    </li>
  );
}

/**
 * Monthly and annual reports. Generating stores an immutable snapshot of the data;
 * opening, exporting or deleting a report never recomputes it. Exports go through
 * the native save dialog opened in Rust: the screen only learns the file name.
 */
export function ReportsScreen(props: { today: string }) {
  const [list, setList] = useState<ReportMeta[]>();
  const [current, setCurrent] = useState<Report & { id: number }>();
  const [month, setMonth] = useState(() => previousMonth(props.today));
  const [year, setYear] = useState(() => Number(props.today.slice(0, 4)));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const [notice, setNotice] = useState<string>();
  const maxMonth = props.today.slice(0, 7);
  const maxYear = Number(props.today.slice(0, 4));

  const load = useCallback(() => api.listReports().then(setList, (e) => setError(errorMessage(e))), []);
  useEffect(() => {
    void load();
  }, [load]);

  async function open(id: number) {
    setError(undefined);
    setNotice(undefined);
    try {
      const r = await api.getReport(id);
      setCurrent({ ...r, id });
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function generate(kind: "monthly" | "annual") {
    setBusy(true);
    setError(undefined);
    setNotice(undefined);
    try {
      const meta = kind === "monthly" ? await api.generateMonthlyReport(month, props.today) : await api.generateAnnualReport(year, props.today);
      await load();
      await open(meta.id);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  async function remove(id: number) {
    setError(undefined);
    try {
      await api.deleteReport(id);
      if (current?.id === id) setCurrent(undefined);
      setNotice("Informe borrado.");
      await load();
    } catch (e) {
      setError(errorMessage(e));
    }
  }

  async function exportAs(format: ExportFormat) {
    if (!current) return;
    setBusy(true);
    setError(undefined);
    setNotice(undefined);
    try {
      const out = await api.exportReport(current.id, format);
      if (out.saved) setNotice(`Guardado como ${out.saved}.`);
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setBusy(false);
    }
  }

  const years: number[] = [];
  for (let y = maxYear; y >= Math.max(2000, maxYear - 10); y--) years.push(y);

  return (
    <div className="reports">
      <aside className="reports-side" aria-label="Informes">
        <section className="report-generate" aria-label="Generar informe">
          <h2>Generar</h2>
          <div className="row">
            <label className="field">
              <span>Mes</span>
              <input type="month" value={month} min="2000-01" max={maxMonth} onChange={(e) => setMonth(e.target.value)} />
            </label>
            <button type="button" className="btn btn-primary" disabled={busy || !month} onClick={() => void generate("monthly")}>
              Informe mensual
            </button>
          </div>
          <div className="row">
            <label className="field">
              <span>Año</span>
              <select value={year} onChange={(e) => setYear(Number(e.target.value))}>
                {years.map((y) => (
                  <option key={y} value={y}>
                    {y}
                  </option>
                ))}
              </select>
            </label>
            <button type="button" className="btn btn-ghost" disabled={busy} onClick={() => void generate("annual")}>
              Informe anual
            </button>
          </div>
          <p className="muted small">
            Al generarlo se guarda una copia de tus datos de ese momento: el informe no cambia aunque luego corrijas resultados. Para ver las
            correcciones, genera uno nuevo. Un periodo en curso incluye los datos hasta hoy.
          </p>
        </section>
        <section aria-label="Informes guardados">
          <h2>Guardados</h2>
          {!list ? (
            <p className="loading">Cargando…</p>
          ) : list.length === 0 ? (
            <p className="muted small">Aún no has generado ningún informe.</p>
          ) : (
            <ul className="report-list">
              {list.map((m) => (
                <ReportRow key={m.id} m={m} open={current?.id === m.id} onOpen={() => void open(m.id)} onDelete={() => remove(m.id)} />
              ))}
            </ul>
          )}
        </section>
      </aside>
      <main className="reports-main">
        {error && (
          <p className="banner banner-error" role="alert">
            {error}
          </p>
        )}
        {notice && (
          <p className="banner" role="status">
            {notice}
          </p>
        )}
        {current ? (
          <>
            <header className="report-head">
              <div>
                <p className="eyebrow">{kindLabel(current)}</p>
                <h1>{periodLabel(current.period)}</h1>
                <p className="muted small">
                  Datos hasta {formatDay(current.data_until)}
                  {current.data_until < current.period_to ? " (periodo en curso)" : ""} · generado {instantText(current.generated_at)} ·{" "}
                  {current.sources.length} registros de origen guardados
                </p>
              </div>
              <div className="row" role="group" aria-label="Exportar">
                {FORMATS.map((f) => (
                  <button key={f.id} type="button" className="btn btn-ghost small" disabled={busy} onClick={() => void exportAs(f.id)}>
                    Exportar {f.label}
                  </button>
                ))}
              </div>
            </header>
            <ReportView report={current} />
          </>
        ) : (
          <>
            <h1 className="sr-only">Informes</h1>
            <EmptyState title="Ningún informe abierto">Genera un informe del mes o del año con el panel de la izquierda, o abre uno guardado.</EmptyState>
          </>
        )}
      </main>
    </div>
  );
}
