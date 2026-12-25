import { useCallback, useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { ActivityView } from "../../ipc/bindings/ActivityView";
import type { BatchMeta } from "../../ipc/bindings/BatchMeta";
import type { DataKind } from "../../ipc/bindings/DataKind";
import type { SeriesView } from "../../ipc/bindings/SeriesView";
import type { SleepNightView } from "../../ipc/bindings/SleepNightView";
import { formatDay } from "../assessment/labels";
import { formatBytes } from "../../shared/units";
import { instantText } from "../goals/labels";
import { durationText, KIND_LABEL, SLEEP_NOTE, valueText } from "./labels";

const FORMAT: Record<string, string> = { csv: "CSV", json: "JSON", gpx: "GPX", tcx: "TCX", fit: "FIT", apple_health_export: "Apple Health" };

function Data(props: { batch: BatchMeta }) {
  const [series, setSeries] = useState<SeriesView[]>();
  const [acts, setActs] = useState<ActivityView[]>();
  const [nights, setNights] = useState<SleepNightView[]>();
  const [error, setError] = useState<string>();
  const { batch } = props;
  useEffect(() => {
    const kinds = batch.consent.filter((k) => k !== "activity" && k !== "sleep");
    Promise.all([
      Promise.all(kinds.map((k) => api.getImportedSeries(k as DataKind, 200))),
      batch.consent.includes("activity") ? api.listImportedActivities(200) : Promise.resolve([]),
      batch.consent.includes("sleep") ? api.listImportedSleep(500) : Promise.resolve([]),
    ]).then(
      ([s, a, z]) => {
        setSeries(s);
        setActs(a.filter((x) => x.batch_id === batch.id));
        setNights(z.filter((x) => x.batch_id === batch.id));
      },
      (e) => setError(errorMessage(e)),
    );
  }, [batch]);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!series || !acts || !nights) return <p className="loading">Cargando…</p>;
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
      {nights.length > 0 && (
        <section aria-label="Sueño">
          <h4>Sueño</h4>
          <p className="small muted">{SLEEP_NOTE}</p>
          <table className="imp-table">
            <thead>
              <tr>
                <th scope="col">Noche (día en que termina)</th>
                <th scope="col">Dormido</th>
                <th scope="col">En cama</th>
                <th scope="col">Despierto</th>
                <th scope="col">Fases</th>
                <th scope="col">Origen</th>
              </tr>
            </thead>
            <tbody>
              {nights.slice(0, 30).map((n, i) => (
                <tr key={i}>
                  <td>{formatDay(n.local_day)}</td>
                  <td>{n.asleep_s > 0 ? durationText(n.asleep_s) : "—"}</td>
                  <td>{n.in_bed_s > 0 ? durationText(n.in_bed_s) : "—"}</td>
                  <td>{n.awake_s > 0 ? durationText(n.awake_s) : "—"}</td>
                  <td className="small muted">
                    {n.core_s + n.deep_s + n.rem_s > 0
                      ? `ligero/intermedio ${durationText(n.core_s)} · profundo ${durationText(n.deep_s)} · REM ${durationText(n.rem_s)}`
                      : "sin fases"}
                    {n.sessions > 1 ? ` · ${n.sessions} periodos` : ""}
                  </td>
                  <td className="small muted">{n.source_name}</td>
                </tr>
              ))}
            </tbody>
          </table>
          {nights.length > 30 && <p className="small muted">Se muestran las 30 más recientes de {nights.length}.</p>}
        </section>
      )}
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
          {FORMAT[b.adapter_id] ?? b.adapter_id} · {formatBytes(b.size_bytes)} · origen «{b.source_name}» · importado {instantText(b.imported_at)}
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
