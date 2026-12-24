import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ExportFormat } from "../../ipc/bindings/ExportFormat";
import type { Report } from "../../ipc/bindings/Report";
import type { ReportMeta } from "../../ipc/bindings/ReportMeta";
import { Fold } from "../../shared/Fold";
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

const newest = (list: ReportMeta[]) => [...list].sort((a, b) => b.generated_at.localeCompare(a.generated_at) || b.id - a.id)[0];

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
  // The last report could not be opened by itself: the rest of the screen still works.
  const [unreadable, setUnreadable] = useState(false);
  const [notice, setNotice] = useState<string>();
  const maxMonth = props.today.slice(0, 7);
  const maxYear = Number(props.today.slice(0, 4));

  const load = async () => {
    try {
      const l = await api.listReports();
      setList(l);
      return l;
    } catch (e) {
      setError(errorMessage(e));
      return [];
    }
  };
  const show = useCallback(async (id: number) => {
    try {
      const r = await api.getReport(id);
      setCurrent({ ...r, id });
    } catch (e) {
      setUnreadable(true);
      setError(errorMessage(e));
    }
  }, []);
  useEffect(() => {
    // The newest saved report, as it was stored.
    api.listReports().then(
      (l) => {
        setList(l);
        const last = newest(l);
        if (last) void show(last.id);
      },
      (e) => setError(errorMessage(e)),
    );
  }, [show]);

  async function open(id: number) {
    setError(undefined);
    setNotice(undefined);
    await show(id);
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
      const last = newest(await load());
      if (current?.id === id) {
        setCurrent(undefined);
        if (last) await show(last.id);
      }
      setNotice("Informe borrado.");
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

  const generateForm = (
    <section className="report-generate" aria-label="Generar informe">
      <div className="row">
        <label className="field">
          <span>Mes</span>
          <input type="month" value={month} min="2000-01" max={maxMonth} onChange={(e) => setMonth(e.target.value)} />
        </label>
        <button type="button" className="btn btn-primary" disabled={busy || !month} onClick={() => void generate("monthly")}>
          Generar informe mensual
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
        <button type="button" className="btn" disabled={busy} onClick={() => void generate("annual")}>
          Generar informe anual
        </button>
      </div>
      <p className="muted small">
        Se guarda una copia de tus datos de ese momento: el informe no cambia aunque luego corrijas resultados. Para ver las correcciones, genera
        uno nuevo. Un periodo en curso incluye los datos hasta hoy.
      </p>
    </section>
  );

  const saved = (
    <section aria-label="Informes guardados">
      <h3>Guardados</h3>
      <ul className="report-list">
        {list?.map((m) => (
          <ReportRow key={m.id} m={m} open={current?.id === m.id} onOpen={() => void open(m.id)} onDelete={() => remove(m.id)} />
        ))}
      </ul>
    </section>
  );

  return (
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
          <header>
            <p className="eyebrow">{kindLabel(current)}</p>
            <h1>{periodLabel(current.period)}</h1>
            <p className="muted small">
              Datos hasta {formatDay(current.data_until)}
              {current.data_until < current.period_to ? " (periodo en curso)" : ""}, generado {instantText(current.generated_at)}
            </p>
          </header>
          {/* Another report starts folded again. */}
          <ReportView key={current.id} report={current} />
          <Fold summary="Guardar en un archivo">
            <div className="row" role="group" aria-label="Exportar">
              {FORMATS.map((f) => (
                <button key={f.id} type="button" className="btn" disabled={busy} onClick={() => void exportAs(f.id)}>
                  Exportar {f.label}
                </button>
              ))}
            </div>
            <p className="muted small">{current.sources.length} registros de origen guardados con el informe.</p>
          </Fold>
          <Fold summary="Otros periodos">
            {generateForm}
            {saved}
          </Fold>
        </>
      ) : (
        <>
          <h1>Informes</h1>
          {!list ? (
            error ? (
              generateForm
            ) : (
              <p className="loading">Cargando…</p>
            )
          ) : list.length === 0 ? (
            <>
              <EmptyState title="Tu mes, en un vistazo">Aún no has generado ningún informe. Elige un periodo: verás qué has entrenado, qué ha cambiado y qué falta por medir.</EmptyState>
              {generateForm}
            </>
          ) : unreadable ? (
            <>
              <p>Abre otro informe guardado o genera uno nuevo.</p>
              {generateForm}
              {saved}
            </>
          ) : (
            <p className="loading">Abriendo el último informe…</p>
          )}
        </>
      )}
    </main>
  );
}
