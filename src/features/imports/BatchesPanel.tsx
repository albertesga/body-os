import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ActivityView } from "../../ipc/bindings/ActivityView";
import type { BatchMeta } from "../../ipc/bindings/BatchMeta";
import type { DataKind } from "../../ipc/bindings/DataKind";
import type { SeriesView } from "../../ipc/bindings/SeriesView";
import { formatDay } from "../assessment/labels";
import { instantText, sizeText } from "../goals/labels";
import { durationText, KIND_LABEL, valueText } from "./labels";

const FORMAT: Record<string, string> = { csv: "CSV", json: "JSON", gpx: "GPX", tcx: "TCX", fit: "FIT" };

function Data(props: { batch: BatchMeta }) {
  const [series, setSeries] = useState<SeriesView[]>();
  const [acts, setActs] = useState<ActivityView[]>();
  const [error, setError] = useState<string>();
  const { batch } = props;
  useEffect(() => {
    const kinds = batch.consent.filter((k) => k !== "activity");
    Promise.all([
      Promise.all(kinds.map((k) => api.getImportedSeries(k as DataKind, 200))),
      batch.consent.includes("activity") ? api.listImportedActivities(200) : Promise.resolve([]),
    ]).then(
      ([s, a]) => {
        setSeries(s);
        setActs(a.filter((x) => x.batch_id === batch.id));
      },
      (e) => setError(errorMessage(e)),
    );
  }, [batch]);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!series || !acts) return <p className="loading">Cargando…</p>;
  return (
    <div className="imp-data">
      {series.map((s) => {
        const pts = s.points.filter((p) => p.batch_id === batch.id);
        if (pts.length === 0) return null;
        return (
          <section key={s.kind} aria-label={KIND_LABEL[s.kind]}>
            <h4>{KIND_LABEL[s.kind]}</h4>
            <table className="imp-table">
              <thead>
                <tr>
                  <th scope="col">Día</th>
                  <th scope="col">{s.daily ? "Total o media del día" : "Valor"}</th>
                  <th scope="col">Dato original</th>
                </tr>
              </thead>
              <tbody>
                {pts.slice(0, 30).map((p, i) => (
                  <tr key={i}>
                    <td>{formatDay(p.day)}</td>
                    <td>
                      {valueText(s.kind, p.value)}
                      {p.hrv_method ? ` (${p.hrv_method.toUpperCase()})` : ""}
                    </td>
                    <td className="muted small">{p.raw}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {pts.length > 30 && <p className="small muted">Se muestran los 30 más recientes de {pts.length}.</p>}
          </section>
        );
      })}
      {acts.length > 0 && (
        <section aria-label="Actividades">
          <h4>Actividades</h4>
          <table className="imp-table">
            <thead>
              <tr>
                <th scope="col">Día</th>
                <th scope="col">Deporte</th>
                <th scope="col">Duración</th>
                <th scope="col">Distancia</th>
              </tr>
            </thead>
            <tbody>
              {acts.slice(0, 30).map((a) => (
                <tr key={a.id}>
                  <td>{formatDay(a.local_day)}</td>
                  <td>
                    {a.sport}
                    {a.origin_note ? <span className="muted small"> · {a.origin_note}</span> : null}
                  </td>
                  <td>{durationText(a.duration_s)}</td>
                  <td>{a.distance_m === null ? "—" : valueText("distance_walk_run", a.distance_m)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </div>
  );
}

function Row(props: { b: BatchMeta; onDeleted: () => void; onError: (m: string) => void }) {
  const { b } = props;
  const [open, setOpen] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const deleted = b.deleted_at !== null;
  async function remove() {
    try {
      await api.deleteImportBatch(b.id);
      setConfirm(false);
      props.onDeleted();
    } catch (e) {
      props.onError(errorMessage(e));
    }
  }
  return (
    <li className="imp-batch" data-deleted={deleted || undefined}>
      <div className="imp-batch-head">
        <strong>{b.file_name}</strong>
        <span className="muted small">
          {FORMAT[b.adapter_id] ?? b.adapter_id} · {sizeText(b.size_bytes)} · origen «{b.source_name}» · importado {instantText(b.imported_at)}
        </span>
        <span className="small">
          {b.consent.map((k) => KIND_LABEL[k]).join(", ")} ·{" "}
          {deleted ? `borrado ${instantText(b.deleted_at!)}` : `${b.live_rows} ${b.live_rows === 1 ? "fila guardada" : "filas guardadas"}`}
        </span>
        <span className="muted small" title={b.sha256}>
          SHA-256 {b.sha256.slice(0, 16)}…
        </span>
      </div>
      {!deleted && (
        <div className="row">
          <button type="button" className="btn btn-ghost small" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
            {open ? "Ocultar datos" : "Ver datos"}
          </button>
          {confirm ? (
            <>
              <span className="small">
                ¿Borrar los {b.live_rows} datos de este lote? Tus mediciones y entrenamientos propios no se tocan.
              </span>
              <button type="button" className="btn btn-ghost small" onClick={() => void remove()}>
                Sí, borrar lote
              </button>
              <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(false)}>
                No
              </button>
            </>
          ) : (
            <button type="button" className="btn btn-ghost small" onClick={() => setConfirm(true)} aria-label={`Borrar el lote ${b.file_name}`}>
              Borrar lote
            </button>
          )}
        </div>
      )}
      {open && !deleted && <Data batch={b} />}
    </li>
  );
}

/** What was imported, from which file and source, with the option to delete a whole batch. */
export function BatchesPanel(props: { refreshKey: number }) {
  const [list, setList] = useState<BatchMeta[]>();
  const [error, setError] = useState<string>();
  const load = useCallback(() => api.listImportBatches().then(setList, (e) => setError(errorMessage(e))), []);
  useEffect(() => {
    void load();
  }, [load, props.refreshKey]);
  return (
    <section className="imp-step" aria-label="Lotes y procedencia">
      <h2>Lotes y procedencia</h2>
      <p className="small muted">
        Cada importación es un lote con su archivo, su origen y lo que aceptaste. Los datos importados se guardan aparte de tus mediciones y entrenamientos: nunca los
        modifican. Borrar un lote elimina solo sus datos importados.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!list ? (
        <p className="loading">Cargando…</p>
      ) : list.length === 0 ? (
        <p className="muted">Todavía no has importado nada.</p>
      ) : (
        <ul className="imp-batches">
          {list.map((b) => (
            <Row key={b.id} b={b} onDeleted={() => void load()} onError={setError} />
          ))}
        </ul>
      )}
    </section>
  );
}
