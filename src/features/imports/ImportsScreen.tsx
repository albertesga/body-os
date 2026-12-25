import { useState } from "react";
import { BatchesPanel } from "./BatchesPanel";
import { ComparePanel } from "./ComparePanel";
import { ImportWizard } from "./ImportWizard";
import type { SyncReport } from "../../ipc/bindings/SyncReport";
import { SourcesPanel } from "./SourcesPanel";

export type ImportsTab = "import" | "batches" | "compare" | "sources";

/**
 * Data from other apps and devices. It lives apart from the manual history: the dashboard,
 * reports and recommendations keep using only what was measured or trained in Body OS.
 */
export function ImportsScreen(props: { today: string; initialTab?: ImportsTab; onSync: (r: SyncReport) => void }) {
  const [tab, setTab] = useState<ImportsTab>(props.initialTab ?? "import");
  const [refresh, setRefresh] = useState(0);
  return (
    <main className="imports">
      <div className="imp-head">
        <h1>Importar datos</h1>
        <div className="segmented" role="tablist" aria-label="Vista">
          <button type="button" role="tab" aria-selected={tab === "import"} className="btn btn-ghost" onClick={() => setTab("import")}>
            Importar
          </button>
          <button type="button" role="tab" aria-selected={tab === "batches"} className="btn btn-ghost" onClick={() => setTab("batches")}>
            Lotes y procedencia
          </button>
          <button type="button" role="tab" aria-selected={tab === "compare"} className="btn btn-ghost" onClick={() => setTab("compare")}>
            Comparar
          </button>
          <button type="button" role="tab" aria-selected={tab === "sources"} className="btn btn-ghost" onClick={() => setTab("sources")}>
            Fuentes
          </button>
        </div>
      </div>
      <p className="banner banner-warn" role="note">
        Dato importado de otra app o dispositivo, no medido por ti en Body OS. No diagnostica ni sustituye a un profesional de la salud; ante síntomas, consulta a uno.
      </p>
      {tab === "import" ? (
        <ImportWizard onImported={() => setRefresh((r) => r + 1)} />
      ) : tab === "batches" ? (
        <BatchesPanel refreshKey={refresh} />
      ) : tab === "sources" ? (
        <SourcesPanel refreshKey={refresh} today={props.today} onSync={props.onSync} onImport={() => setTab("import")} />
      ) : (
        <ComparePanel refreshKey={refresh} />
      )}
    </main>
  );
}
