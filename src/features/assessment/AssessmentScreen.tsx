import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AssessmentLibrary } from "../../ipc/bindings/AssessmentLibrary";
import type { CustomMetric } from "../../ipc/bindings/CustomMetric";
import type { EvidenceClass } from "../../ipc/bindings/EvidenceClass";
import type { MetricCard } from "../../ipc/bindings/MetricCard";
import type { MetricCategory } from "../../ipc/bindings/MetricCategory";
import { ExerciseArt } from "../../shared/ExerciseArt";
import { Fold } from "../../shared/Fold";
import { type ById, CATEGORY_PICTURE, metricPicture, pictureOf, type Visual } from "../../shared/pictures";
import { useHeadingFocus } from "../../shared/useHeadingFocus";
import { fmt, fmtDay } from "../dashboard/labels";
import { CustomMetricForm } from "./CustomMetricForm";
import { CATEGORIES, EVIDENCE_LABELS, INTENSITY_LABELS, SIDE_LABELS } from "./labels";
import { MetricPanel } from "./MetricPanel";
import { MonthCompare } from "./MonthCompare";
import { allMetrics } from "./model";

type Side = { kind: "metric"; id: string } | { kind: "new"; category: MetricCategory } | { kind: "edit"; metric: CustomMetric } | null;

type Latest = { id: string; name: string; value: string; evidence: EvidenceClass; on: string };

const PICTURE_NOTE = "Los dibujos orientan, no muestran la prueba. Cómo se hace está en la ficha de cada una.";

/** Last stored value of each metric, newest first; both sides together. */
function latestValues(cards: MetricCard[]): Latest[] {
  const out = new Map<string, Latest>();
  for (const c of cards) {
    if (c.source !== "assessment" || !c.current) continue;
    const side = SIDE_LABELS[c.side];
    const value = `${side ? `${side} ` : ""}${fmt(c.current.value, c.display_unit, c.display_step_si)}`;
    const known = out.get(c.ref_id);
    out.set(c.ref_id, {
      id: c.ref_id,
      name: c.name,
      evidence: c.evidence_class,
      value: known ? `${known.value}, ${value.toLowerCase()}` : value,
      on: known && known.on > c.current.on ? known.on : c.current.on,
    });
  }
  return [...out.values()].sort((x, y) => y.on.localeCompare(x.on));
}

/** Tests and measures, apart from training: measuring is not training. */
export function AssessmentScreen(props: { today: string; initialMetricId?: string | null }) {
  const { today } = props;
  const [lib, setLib] = useState<AssessmentLibrary>();
  const [byId, setById] = useState<ById>();
  // Undefined while loading or if it fails: the screen works the same without them.
  const [latest, setLatest] = useState<Latest[]>();
  const [error, setError] = useState<string>();
  const [months, setMonths] = useState(false);
  const [category, setCategory] = useState<MetricCategory | "all">("all");
  const [cls, setCls] = useState<EvidenceClass | "all">("all");
  const [side, setSide] = useState<Side>(props.initialMetricId ? { kind: "metric", id: props.initialMetricId } : null);
  const [showRetired, setShowRetired] = useState(false);
  const title = useHeadingFocus(months ? "months" : category);
  const load = () => api.getAssessmentLibrary().then(setLib, (e) => setError(errorMessage(e)));
  const loadLatest = useCallback(() => {
    api.getDashboard("all", false, today).then((d) => setLatest(latestValues(d.dimensions.flatMap((x) => x.subdimensions.flatMap((y) => y.cards)))), () => setLatest(undefined));
  }, [today]);
  useEffect(() => {
    void load();
    api.getExerciseLibrary().then((l) => setById(new Map(l.exercises.map((e) => [e.id, e]))), () => setById(undefined));
  }, []);
  useEffect(loadLatest, [loadLatest]);
  const metrics = useMemo(() => (lib ? allMetrics(lib) : []), [lib]);
  if (error) return <p className="banner banner-error" role="alert">{error}</p>;
  if (!lib) return <p className="loading">Cargando…</p>;
  const visible = metrics.filter(
    (m) => (cls === "all" || m.spec.evidence_class === cls) && (showRetired || (!m.deprecated && !m.archived)),
  );
  const filtering = cls !== "all" || showRetired;
  const cats = CATEGORIES.filter((c) => category === "all" || c.id === category);
  const selected = side?.kind === "metric" ? metrics.find((m) => m.spec.id === side.id) : undefined;
  const openMetric = (id: string) => setSide({ kind: "metric", id });
  const close = () => {
    setSide(null);
    loadLatest();
  };
  /** Without a drawing that fits, the name takes its place. */
  const art = (v: Visual, name: string) => byId && <ExerciseArt exercise={v.exercise ?? { name: { es: name, en: name } }} decorative />;

  const home = (
    <>
      {latest && latest.length > 0 && (
        <section aria-labelledby="own-title">
          <h2 id="own-title">Tus últimas medidas</h2>
          <ul className="tile-grid">
            {latest.map((m) => {
              const look = metricPicture(m.id, metrics.find((x) => x.spec.id === m.id)?.spec.category, byId);
              return (
                <li key={m.id}>
                  <button type="button" className="tile" data-zone={look.zone} onClick={() => openMetric(m.id)}>
                    {art(look, m.name)}
                    <span className="tile-name">{m.name}</span>
                    <span className="tile-value">{m.value}</span>
                    <span className="tile-note">
                      {EVIDENCE_LABELS[m.evidence]}, {fmtDay(m.on)}
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        </section>
      )}
      {latest?.length === 0 && (
        <p className="start-here">
          <strong>Empieza por lo más fácil: tu peso y tu cintura.</strong> Son medidas sencillas y no fatigan.{" "}
          <button type="button" className="btn btn-primary" onClick={() => openMetric("body-mass")}>
            Apuntar el peso
          </button>{" "}
          <button type="button" className="btn" onClick={() => openMetric("waist-circumference")}>
            Apuntar la cintura
          </button>
        </p>
      )}
      <section aria-labelledby="cats-title">
        <h2 id="cats-title">¿Qué quieres medir?</h2>
        <p className="muted small">{PICTURE_NOTE}</p>
        <ul className="tile-grid">
          {CATEGORIES.map((c) => {
            const look = pictureOf([CATEGORY_PICTURE[c.id]], byId);
            const n = visible.filter((m) => m.spec.category === c.id).length;
            return (
              <li key={c.id}>
                <button type="button" className="tile" data-zone={look.zone} onClick={() => setCategory(c.id)}>
                  {art(look, c.label)}
                  <span className="tile-name">{c.label}</span>
                  <span className="tile-note">{n === 0 ? "Crea tu propia métrica" : `${n} ${n === 1 ? "prueba" : "pruebas"}`}</span>
                </button>
              </li>
            );
          })}
        </ul>
      </section>
    </>
  );

  const lists = cats.map((c) => {
    const items = visible.filter((m) => m.spec.category === c.id);
    return (
      <section key={c.id} className="metric-group" aria-labelledby={`cat-${c.id}`}>
        <h2 id={`cat-${c.id}`}>{c.label}</h2>
        {items.length === 0 && <p className="muted">Sin pruebas{cls !== "all" ? " con este filtro" : " de catálogo"}.</p>}
        <ul className="tile-grid">
          {items.map((m) => {
            const look = metricPicture(m.spec.id, m.spec.category, byId);
            return (
              <li key={m.spec.id}>
                <button
                  type="button"
                  className="tile"
                  data-zone={look.zone}
                  aria-pressed={side?.kind === "metric" && side.id === m.spec.id}
                  onClick={() => openMetric(m.spec.id)}
                >
                  {art(look, m.spec.name)}
                  <span className="tile-name">{m.spec.name}</span>
                  <span className="tile-note">
                    {EVIDENCE_LABELS[m.spec.evidence_class]}, {INTENSITY_LABELS[m.spec.intensity].toLowerCase()}
                    {(m.archived || m.deprecated) && <span className="tag">{m.archived ? "Archivada" : "Obsoleta"}</span>}
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
        <button type="button" className="btn" onClick={() => setSide({ kind: "new", category: c.id })}>
          Crear métrica propia
        </button>
      </section>
    );
  });

  return (
    <div className="library measure" data-panel={side ? "" : undefined}>
      <div className="library-main">
        <h1 ref={title} tabIndex={-1}>
          Medirte
        </h1>
        {months ? (
          <>
            <button type="button" className="as-link" onClick={() => setMonths(false)}>
              ‹ Volver a las medidas
            </button>
            <h2>Comparar meses</h2>
            <MonthCompare today={today} />
          </>
        ) : (
          <>
            {category === "all" ? (
              <p className="muted">Entrenar no es medir: lo de aquí no sale de tus entrenamientos y se guarda sin poder borrarse.</p>
            ) : (
              <button type="button" className="as-link" onClick={() => setCategory("all")}>
                ‹ Todas las categorías
              </button>
            )}
            {(category !== "all" || filtering) && <p className="muted small">{PICTURE_NOTE}</p>}
            {category === "all" && !filtering ? home : lists}
            <Fold summary="Filtrar pruebas y comparar meses">
              <div className="filters">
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
                <button type="button" className="btn" onClick={() => setMonths(true)}>
                  Comparar meses
                </button>
              </div>
            </Fold>
          </>
        )}
      </div>
      {side?.kind === "metric" && selected && (
        <MetricPanel
          key={selected.spec.id}
          lib={lib}
          view={selected}
          today={today}
          onClose={close}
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
