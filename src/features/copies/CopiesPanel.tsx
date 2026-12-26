// Ajustes → Copias: everything of Plan OS in one file, and the way back to it.
import { useState } from "react";
import { api } from "../../ipc/api";
import type { FullCopies } from "../../ipc/bindings/FullCopies";
import type { SavedCopy } from "../../ipc/bindings/SavedCopy";
import { Problem, useAct } from "../../shared/bits";
import { Saved } from "../../shared/dataForms";
import { formatBytes } from "../../shared/units";
import { useLoad } from "../../shared/useLoad";
import { useToday } from "../../shared/useToday";
import { partsText } from "./labels";
import { Restore } from "./Restore";

export function CopiesPanel({ onRestored }: { onRestored: () => void }) {
  const { data, error } = useLoad(api.getFullCopies);
  return (
    <div className="settings-body learn-data">
      <h2>Copias</h2>
      <Problem text={error} />
      {!data && !error && <p className="loading">Cargando…</p>}
      {data && (
        <>
          <Save info={data} />
          <section aria-labelledby="restore-copy">
            <h3 id="restore-copy">Volver a una copia</h3>
            <p>Plan OS queda como estaba el día de la copia. Verás qué lleva antes de confirmarlo.</p>
            <Restore info={data} onRestored={onRestored} />
          </section>
        </>
      )}
    </div>
  );
}

function Save({ info }: { info: FullCopies }) {
  const [media, setMedia] = useState(true);
  const [saved, setSaved] = useState<SavedCopy | null>(null);
  const { busy, error, act } = useAct();
  const today = useToday();
  const { files, bytes } = info.media;
  return (
    <section className="save-copy" aria-labelledby="save-copy">
      <h3 id="save-copy">Guardar una copia de todo</h3>
      <p>Un solo fichero con Cuerpo, la Semana, Comida y Aprender. Sirve para volver atrás o para llevarte Plan OS a otro ordenador.</p>
      <p>Lleva datos de salud y va sin cifrar: guárdalo donde solo lo veas tú, mejor fuera de este ordenador.</p>
      {info.closed.length > 0 && (
        <p className="banner banner-warn" role="status">
          Ahora no se puede abrir {partsText(info.closed)}, así que no irá en la copia.
        </p>
      )}
      {files > 0 && (
        <label className="wk-check">
          <input type="checkbox" checked={media} onChange={(e) => setMedia(e.target.checked)} />
          <span>
            Incluir las fotos y los vídeos de tus intentos ({files}, {formatBytes(bytes)})
          </span>
        </label>
      )}
      <Problem text={error} />
      <Saved name={saved?.file ?? null} />
      {saved && saved.missing.length > 0 && (
        <p className="banner banner-warn" role="status">
          No lleva {partsText(saved.missing)}: sus datos no se han podido leer.
        </p>
      )}
      <button type="button" className="btn btn-primary" disabled={busy} onClick={() => void act(() => api.saveFullCopy(files > 0 && media, today), setSaved)}>
        {busy ? "Guardando…" : "Guardar una copia"}
      </button>
    </section>
  );
}
