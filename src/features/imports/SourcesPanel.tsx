import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { IntegrationInfo } from "../../ipc/bindings/IntegrationInfo";
import type { SyncReport } from "../../ipc/bindings/SyncReport";
import { CalendarCard } from "../calendar/CalendarCard";
import { instantText } from "../goals/labels";

const METHOD: Record<IntegrationInfo["method"], string> = {
  file: "Archivo que eliges tú",
  api: "Conexión con su servicio (con tu cuenta)",
  companion_app: "App propia en el iPhone",
  system: "A través de macOS, sin tu cuenta",
};

function Card(props: { i: IntegrationInfo; onImport: () => void }) {
  const { i } = props;
  const ok = i.status === "available";
  return (
    <li className="imp-source" data-status={i.status}>
      <div className="row">
        <h3>{i.name}</h3>
        <span className={`tag ${ok ? "tag-verified" : ""}`}>{ok ? "Disponible" : "No disponible"}</span>
      </div>
      <p className="small muted">{i.source}</p>
      {i.status_reason && <p className="small">{i.status_reason}</p>}
      <dl className="imp-facts">
        <div>
          <dt>Método</dt>
          <dd>{METHOD[i.method]}</dd>
        </div>
        <div>
          <dt>Datos</dt>
          <dd>{i.data_types.length > 0 ? i.data_types.join(", ") : "—"}</dd>
        </div>
        <div>
          <dt>Permisos</dt>
          <dd>{i.permissions.join(". ")}</dd>
        </div>
        <div>
          <dt>Sincronización</dt>
          <dd>{i.sync === "on" ? "Activada" : "Desactivada"}</dd>
        </div>
        <div>
          <dt>Última importación</dt>
          <dd>{i.last_import ? instantText(i.last_import) : "Ninguna"}</dd>
        </div>
      </dl>
      {i.config.length > 0 && (
        <ul className="imp-list small">
          {i.config.map((c) => (
            <li key={c}>{c}</li>
          ))}
        </ul>
      )}
      {i.last_error && <p className="field-error small">Último error: {i.last_error}</p>}
      {ok && i.method === "file" && (
        <button type="button" className="btn btn-ghost small" onClick={props.onImport} aria-label={`Importar archivo ${i.name}`}>
          Importar archivo
        </button>
      )}
    </li>
  );
}

/** Honest registry of sources: what works today (files) and why the rest does not. No accounts, no keys. */
export function SourcesPanel(props: { refreshKey: number; today: string; onImport: () => void; onSync: (r: SyncReport) => void }) {
  const [list, setList] = useState<IntegrationInfo[]>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.listIntegrations().then(setList, (e) => setError(errorMessage(e)));
  }, [props.refreshKey]);
  return (
    <section className="imp-step" aria-label="Fuentes">
      <h2>Fuentes</h2>
      <p className="small muted">
        Ninguna fuente necesita tu cuenta ni tus claves. De las demás apps solo se lee el archivo que eliges, sin red. El calendario del Mac es el único que se sincroniza, si lo conectas.
      </p>
      {error && (
        <p className="banner banner-error" role="alert">
          {error}
        </p>
      )}
      {!list ? (
        <p className="loading">Cargando…</p>
      ) : (
        <ul className="imp-sources-grid">
          {list.map((i) =>
            i.id === "mac_calendar" && i.status === "available" ? (
              <CalendarCard key={i.id} today={props.today} onReport={props.onSync} />
            ) : (
              <Card key={i.id} i={i} onImport={props.onImport} />
            ),
          )}
        </ul>
      )}
    </section>
  );
}
