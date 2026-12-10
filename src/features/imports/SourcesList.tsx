import { useEffect, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { IntegrationInfo } from "../../ipc/bindings/IntegrationInfo";
import { instantText } from "../goals/labels";

/** Honest registry: which sources work today (files) and why the others do not. */
export function SourcesList(props: { refreshKey: number }) {
  const [list, setList] = useState<IntegrationInfo[]>();
  const [error, setError] = useState<string>();
  useEffect(() => {
    api.listIntegrations().then(setList, (e) => setError(errorMessage(e)));
  }, [props.refreshKey]);
  return (
    <details className="imp-sources">
      <summary>Fuentes y estado</summary>
      <p className="small muted">La sincronización automática está desactivada y ninguna fuente necesita tu cuenta ni tus claves.</p>
      {error && <p className="banner banner-error" role="alert">{error}</p>}
      <ul className="imp-list">
        {list?.map((i) => (
          <li key={i.id}>
            <strong>{i.name}</strong> · {i.status === "available" ? "disponible" : "no disponible"}
            {i.status_reason ? ` — ${i.status_reason}` : ""}
            {i.last_import ? ` · última importación ${instantText(i.last_import)}` : ""}
            {i.last_error ? <span className="field-error"> · último error: {i.last_error}</span> : null}
          </li>
        ))}
      </ul>
    </details>
  );
}
