import { useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { EvidenceClass } from "../../ipc/bindings/EvidenceClass";
import type { MetricCategory } from "../../ipc/bindings/MetricCategory";
import { CustomMetricForm } from "./CustomMetricForm";
import { CATEGORIES, EVIDENCE_LABELS, INTENSITY_LABELS } from "./labels";
import { MetricPanel } from "./MetricPanel";
import { MonthCompare } from "./MonthCompare";
import { allMetrics } from "./model";

type Side = { kind: "metric"; id: string } | { kind: "new"; category: MetricCategory } | { kind: "edit"; metric: CustomMetric } | null;

/** Monthly Assessment: separate from training. Measuring is not training. */
export function AssessmentScreen(props: { today: string; initialMetricId?: string | null }) {
  const [lib, setLib] = useState<AssessmentLibrary>();
  const [error, setError] = useState<string>();
  const [tab, setTab] = useState<"library" | "months">("library");
  const [category, setCategory] = useState<MetricCategory | "all">("all");
  const [cls, setCls] = useState<EvidenceClass | "all">("all");
  const [side, setSide] = useState<Side>(props.initialMetricId ? { kind: "metric", id: props.initialMetricId } : null);
  const [showRetired, setShowRetired] = useState(false);
  const load = () => api.getAssessmentLibrary().then(setLib, (e) => setError(errorMessage(e)));
  useEffect(() => {
    void load();
  }, []);
  const metrics = useMemo(() => (lib ? allMetrics(lib) : []), [lib]);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!lib) return <p className="loading">Cargando…</p>;
  const visible = metrics.filter(
    (m) => (cls === "all" || m.spec.evidence_class === cls) && (showRetired || (!m.deprecated && !m.archived)),
  );
  const cats = CATEGORIES.filter((c) => category === "all" || c.id === category);
  const selected = side?.kind === "metric" ? metrics.find((m) => m.spec.id === side.id) : undefined;

  return (
    <div className="library" data-panel={side ? "" : undefined}>
      <div className="library-main">
        <div className="library-head">
          <div>
            <h1>Evaluación</h1>
            <p className="muted">Entrenar no es medir: los resultados de aquí no salen de tus entrenamientos y se guardan sin poder borrarse.</p>
          </div>
          <div className="segmented" role="tablist" aria-label="Vista">
            <button type="button" role="tab" aria-selected={tab === "library"} className="btn btn-ghost" onClick={() => setTab("library")}>Métricas</button>
            <button type="button" role="tab" aria-selected={tab === "months"} className="btn btn-ghost" onClick={() => setTab("months")}>Comparar meses</button>
          </div>
        </div>
        {tab === "months" ? (
          <MonthCompare today={props.today} />
        ) : (
          <>
            <div className="filters">
              <div className="field">
                <label htmlFor="a-cat">Categoría</label>
                <select id="a-cat" value={category} onChange={(e) => setCategory(e.target.value as MetricCategory | "all")}>
                  <option value="all">Todas</option>
                  {CATEGORIES.map((c) => <option key={c.id} value={c.id}>{c.letter}. {c.label}</option>)}
                </select>
              </div>
              <div className="field">
                <label htmlFor="a-cls">Tipo de evidencia</label>
                <select id="a-cls" value={cls} onChange={(e) => setCls(e.target.value as EvidenceClass | "all")}>
                  <option value="all">Todas</option>
                  {(Object.keys(EVIDENCE_LABELS) as EvidenceClass[]).map((k) => <option key={k} value={k}>{EVIDENCE_LABELS[k]}</option>)}
                </select>
              </div>
              <label className="check">
                <input type="checkbox" checked={showRetired} onChange={(e) => setShowRetired(e.target.checked)} /> Mostrar archivadas y obsoletas (con su historial)
              </label>
            </div>
            {cats.map((c) => {
              const items = visible.filter((m) => m.spec.category === c.id);
              return (
                <section key={c.id} className="metric-group" aria-labelledby={`cat-${c.id}`}>
                  <h2 id={`cat-${c.id}`}>{c.letter}. {c.label}</h2>
                  {items.length === 0 ? (
                    <p className="muted small">
                      Sin pruebas{cls !== "all" ? " con este filtro" : " de catálogo"}.{" "}
                      <button type="button" className="btn btn-ghost small" onClick={() => setSide({ kind: "new", category: c.id })}>Crear métrica propia</button>
                    </p>
                  ) : (
                    <ul className="metric-list">
                      {items.map((m) => (
                        <li key={m.spec.id}>
                          <button type="button" className="metric-item" aria-pressed={side?.kind === "metric" && side.id === m.spec.id} onClick={() => setSide({ kind: "metric", id: m.spec.id })}>
                            <span className="metric-name">{m.spec.name}</span>
                            <span className={`tag tag-class-${m.spec.evidence_class}`}>{EVIDENCE_LABELS[m.spec.evidence_class]}</span>
                            <span className="muted small">{INTENSITY_LABELS[m.spec.intensity]}</span>
                            {(m.archived || m.deprecated) && <span className="tag">{m.archived ? "Archivada" : "Obsoleta"}</span>}
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </section>
              );
            })}
            <button type="button" className="btn" onClick={() => setSide({ kind: "new", category: category === "all" ? "skills-calisthenics" : category })}>
              Crear métrica propia
            </button>
          </>
        )}
      </div>
      {side?.kind === "metric" && selected && (
        <MetricPanel
          key={selected.spec.id}
          lib={lib}
          view={selected}
          today={props.today}
          onClose={() => setSide(null)}
          onEdit={selected.custom ? () => setSide({ kind: "edit", metric: selected.custom! }) : undefined}
        />
      )}
      {(side?.kind === "new" || side?.kind === "edit") && (
        <CustomMetricForm
          existing={side.kind === "edit" ? side.metric : null}
          initialCategory={side.kind === "new" ? side.category : undefined}
          onCancel={() => setSide(null)}
          onSaved={(m) => {
            void load();
            setSide({ kind: "metric", id: m.id });
          }}
        />
      )}
    </div>
  );
}
