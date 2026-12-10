import { useState } from "react";
import { BatchesPanel } from "./BatchesPanel";
import { ComparePanel } from "./ComparePanel";
import { ImportWizard } from "./ImportWizard";
import { SourcesList } from "./SourcesList";

type Tab = "import" | "batches" | "compare";

/**
 * Data from other apps and devices. It lives apart from the manual history: the dashboard,
 * reports and recommendations keep using only what was measured or trained in Body OS.
 */
export function ImportsScreen() {
  const [tab, setTab] = useState<Tab>("import");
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
        </div>
      </div>
      <p className="banner banner-warn" role="note">
        Dato importado de otra app o dispositivo, no medido por ti en Body OS. No diagnostica ni sustituye a un profesional de la salud; ante síntomas, consulta a uno.
      </p>
      {tab === "import" ? (
        <>
          <ImportWizard onImported={() => setRefresh((r) => r + 1)} />
          <SourcesList refreshKey={refresh} />
        </>
      ) : tab === "batches" ? (
        <BatchesPanel refreshKey={refresh} />
      ) : (
        <ComparePanel refreshKey={refresh} />
      )}
    </main>
  );
}
