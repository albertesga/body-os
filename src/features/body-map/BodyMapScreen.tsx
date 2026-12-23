import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type WheelEvent } from "react";
import type { MuscleRegion } from "../../ipc/bindings/MuscleRegion";
import type { RegionStatus } from "../../ipc/bindings/RegionStatus";
import { ACTIVITY_LABELS, MAP_LEGEND_NOTE, TREND_LABELS } from "../dashboard/labels";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { BodyView } from "../../ipc/bindings/BodyView";
import { BodyMap, type RegionEvent } from "./BodyMap";
import type { Coverage } from "../../ipc/bindings/Coverage";
import { useExerciseLibrary } from "../exercises/useExerciseLibrary";
import { MusclePanel } from "./MusclePanel";
import { RegionList } from "./RegionList";
import { applyActivation, type SelectionMode } from "./selection";
import { useMuscleSelection } from "./useMuscleSelection";

const ZOOM_MIN = 1;
const ZOOM_MAX = 3;
const ZOOM_STEP = 0.25;
const clampZoom = (z: number) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));

type Tip = { id: string; x: number; y: number };

const ACTIVITIES = ["unselected", "selected-untrained", "trained", "assessed"] as const;
const TRENDS = ["improving", "stalled", "insufficient"] as const;

function LegendItems(props: { activities: readonly (typeof ACTIVITIES)[number][]; trends: readonly (typeof TRENDS)[number][] }) {
  return (
    <>
      {props.activities.map((a) => (
        <span key={a} className="legend-item">
          <span className={`swatch swatch-activity-${a}`} aria-hidden="true" /> {ACTIVITY_LABELS[a]}
        </span>
      ))}
      {props.trends.map((t) => (
        <span key={t} className="legend-item">
          <span className={`swatch swatch-trend-${t}`} aria-hidden="true" /> {TREND_LABELS[t]}
        </span>
      ))}
    </>
  );
}

export function BodyMapScreen(
  props: {
    initialHighlightId?: string | null;
    onOpenLibrary?: (muscleId: string) => void;
    /** Performance layer (dashboard): region id → status. */
    performance?: ReadonlyMap<string, RegionStatus>;
    /** Content of the panel's "Métricas" section for a region. */
    renderMetrics?: (region: MuscleRegion) => ReactNode;
    /** Called after the saved selection changes (not on first load). */
    onSelectionChange?: () => void;
  } = {},
) {
  const [catalog, setCatalog] = useState<AnatomyCatalog>();
  const [loadError, setLoadError] = useState<string>();
  const { selected, update, loaded, error: saveError } = useMuscleSelection();
  const [view, setView] = useState<BodyView>("anterior");
  const [mode, setMode] = useState<SelectionMode>("multi");
  const [showDeep, setShowDeep] = useState(false);
  const [zoom, setZoom] = useState(1);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [tip, setTip] = useState<Tip | null>(null);
  const [listOpen, setListOpen] = useState(false);
  const lib = useExerciseLibrary();
  const [highlightId, setHighlightId] = useState<string | null>(props.initialHighlightId ?? null);
  const [coverageMode, setCoverageMode] = useState(false);
  const [performanceMode, setPerformanceMode] = useState(true);
  const stageRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, (e) => setLoadError(errorMessage(e)));
  }, []);

  const firstSelection = useRef(true);
  const { onSelectionChange } = props;
  useEffect(() => {
    if (!loaded) return;
    if (firstSelection.current) {
      firstSelection.current = false;
      return;
    }
    onSelectionChange?.();
  }, [selected, loaded, onSelectionChange]);

  const regions = useMemo(() => new Map((catalog?.regions ?? []).map((r) => [r.id, r])), [catalog]);

  // With the performance layer a click opens the muscle's data; selecting is done from
  // the panel or the list, so looking at a muscle never changes the saved selection.
  const inspectOnly = Boolean(props.performance) && performanceMode && !coverageMode;
  const activate = useCallback(
    ({ id, additive }: RegionEvent) => {
      if (!inspectOnly) update(applyActivation(selected, id, mode, additive));
      setActiveId(id);
    },
    [selected, mode, update, inspectOnly],
  );

  const toggleOne = useCallback((id: string) => update(applyActivation(selected, id, "multi", false)), [selected, update]);

  const relative = useCallback((x: number, y: number) => {
    const box = stageRef.current?.getBoundingClientRect();
    return box ? { x: x - box.left, y: y - box.top } : { x, y };
  }, []);

  const onHover = useCallback(
    (id: string | null, at?: { x: number; y: number }) => setTip(id && at ? { id, ...relative(at.x, at.y) } : null),
    [relative],
  );

  const onFocusRegion = useCallback(
    (id: string, el: Element) => {
      const b = el.getBoundingClientRect();
      setTip({ id, ...relative(b.left + b.width / 2, b.top) });
      setActiveId(id);
    },
    [relative],
  );
  const onBlurRegion = useCallback(() => setTip(null), []);

  function showRegion(id: string) {
    const r = regions.get(id);
    if (!r) return;
    if (!r.views.includes(view)) setView(r.views[0]!);
    if (r.layer === "deep") setShowDeep(true);
    setActiveId(id);
    setListOpen(false);
  }

  function flipView() {
    setTip(null);
    setView((v) => (v === "anterior" ? "posterior" : "anterior"));
  }

  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.target instanceof HTMLInputElement) return;
    if (e.key === "f" || e.key === "F") {
      e.preventDefault();
      flipView();
    } else if (e.key === "Escape") {
      setHighlightId(null);
      setActiveId(null);
      setListOpen(false);
    } else if ((e.key === "+" || e.key === "=") && !e.metaKey && !e.ctrlKey) {
      setZoom((z) => clampZoom(z + ZOOM_STEP));
    } else if (e.key === "-" && !e.metaKey && !e.ctrlKey) {
      setZoom((z) => clampZoom(z - ZOOM_STEP));
    }
  }

  function onWheel(e: WheelEvent<HTMLDivElement>) {
    if (!e.ctrlKey && !e.metaKey) return;
    e.preventDefault();
    setZoom((z) => clampZoom(z - Math.sign(e.deltaY) * ZOOM_STEP));
  }

  if (loadError) return <p className="banner banner-error" role="alert">{loadError}</p>;
  // Wait for the saved selection too: a change before it loads would overwrite it.
  if (!catalog || !loaded) {
    return saveError ? <p className="banner banner-error" role="alert">{saveError}</p> : <p className="loading">Cargando anatomía…</p>;
  }

  const shown = [...(props.performance?.values() ?? [])].filter((r) => {
    const region = regions.get(r.region_id);
    return region !== undefined && region.views.includes(view) && (showDeep || region.layer !== "deep");
  });
  const active = activeId ? regions.get(activeId) : undefined;
  const highlighted = highlightId ? lib.byId.get(highlightId) : undefined;
  const highlight = highlighted
    ? new Map(
        highlighted.muscles
          .filter((m) => m.participation !== "stabilizer")
          .map((m) => [m.muscle_id, m.participation as "primary" | "secondary"] as const),
      )
    : undefined;
  const coverage: ReadonlyMap<string, Coverage> | undefined =
    coverageMode && lib.library ? new Map(lib.library.coverage.map((c) => [c.muscle_id, c.coverage] as const)) : undefined;
  const panelExercises = active
    ? lib.library
      ? lib.library.selection.filter((s) => s.muscle_id === active.muscle_id).map((s) => ({ id: s.exercise_id, role: s.role, exercise: lib.byId.get(s.exercise_id) }))
      : null
    : null;
  const panelCoverage = lib.library?.coverage.find((c) => c.muscle_id === active?.muscle_id)?.coverage ?? "none";
  const tipRegion = tip ? regions.get(tip.id) : undefined;

  return (
    <div className="map-screen" data-panel={active ? "open" : undefined} data-list={listOpen ? "open" : undefined} onKeyDown={onKeyDown}>
      <div className="map-rail">
        <RegionList catalog={catalog} selected={selected} activeId={activeId} onToggle={toggleOne} onShow={showRegion} />
      </div>

      <section className="map-center" aria-label="Mapa corporal">
        <div className="map-toolbar" role="toolbar" aria-label="Controles del mapa">
          <div className="segmented" role="radiogroup" aria-label="Vista">
            {(["anterior", "posterior"] as const).map((v) => (
              <button key={v} type="button" role="radio" aria-checked={view === v} onClick={() => v !== view && flipView()}>
                {v === "anterior" ? "Delante" : "Detrás"}
              </button>
            ))}
          </div>
          <button type="button" className="btn btn-ghost list-toggle" aria-expanded={listOpen} onClick={() => setListOpen((o) => !o)}>
            Músculos
          </button>
          <details className="map-more">
            <summary className="btn btn-ghost">Más opciones</summary>
            <div className="map-more-body">
              <div className="row">
                {props.performance && (
                  <button
                    type="button"
                    className="btn btn-ghost"
                    aria-pressed={performanceMode && !coverageMode}
                    onClick={() => {
                      if (coverageMode) {
                        setCoverageMode(false);
                        setPerformanceMode(true);
                      } else setPerformanceMode((m) => !m);
                    }}
                  >
                    Rendimiento
                  </button>
                )}
                <button type="button" className="btn btn-ghost" aria-pressed={coverageMode} disabled={!lib.library} onClick={() => setCoverageMode((c) => !c)}>
                  Cobertura
                </button>
                <button type="button" className="btn btn-ghost" aria-pressed={showDeep} onClick={() => setShowDeep((d) => !d)}>
                  Capa profunda
                </button>
                <div className="zoom" role="group" aria-label="Zoom">
                  <button type="button" className="icon-btn" aria-label="Alejar" disabled={zoom <= ZOOM_MIN} onClick={() => setZoom((z) => clampZoom(z - ZOOM_STEP))}>
                    −
                  </button>
                  <button type="button" className="zoom-value" aria-label="Restablecer zoom" onClick={() => setZoom(1)}>
                    {Math.round(zoom * 100)}%
                  </button>
                  <button type="button" className="icon-btn" aria-label="Acercar" disabled={zoom >= ZOOM_MAX} onClick={() => setZoom((z) => clampZoom(z + ZOOM_STEP))}>
                    +
                  </button>
                </div>
              </div>
              <div className="row">
                <div className="segmented" role="radiogroup" aria-label="Modo de selección">
                  {(
                    [
                      ["single", "Individual"],
                      ["multi", "Múltiple"],
                    ] as const
                  ).map(([m, label]) => (
                    <button key={m} type="button" role="radio" aria-checked={mode === m} onClick={() => setMode(m)}>
                      {label}
                    </button>
                  ))}
                </div>
                <span className="selection-count" aria-live="polite">
                  {selected.size} {selected.size === 1 ? "seleccionado" : "seleccionados"}
                </span>
                <button type="button" className="btn btn-ghost" disabled={selected.size === 0} onClick={() => update(new Set())}>
                  Limpiar
                </button>
              </div>
              <p className="muted small">
                Teclado: Tab y flechas para moverte, Espacio para marcar, F para girar. Mayús o Cmd con un clic añade a la selección; Ctrl o Cmd con la rueda amplía.
              </p>
            </div>
          </details>
        </div>

        <div className="map-stage" ref={stageRef} onWheel={onWheel} data-zoomed={zoom > 1 || undefined}>
          <BodyMap
            view={view}
            regions={regions}
            selected={selected}
            activeId={activeId}
            showDeep={showDeep}
            highlight={highlight}
            coverage={highlight ? undefined : coverage}
            performance={highlight || coverage || !performanceMode ? undefined : props.performance}
            zoom={zoom}
            onActivate={activate}
            onHover={onHover}
            onFocusRegion={onFocusRegion}
            onBlurRegion={onBlurRegion}
          />
          {tip && tipRegion && (
            <div className="map-tooltip" role="tooltip" style={{ left: tip.x, top: tip.y }}>
              <strong>{tipRegion.common_name.es}</strong>
              <span>{tipRegion.anatomical_name}</span>
            </div>
          )}
        </div>
        {!highlighted && !coverage && performanceMode && props.performance && (
          <div className="map-legend" role="note" aria-label="Leyenda de rendimiento">
            <LegendItems activities={ACTIVITIES.filter((a) => shown.some((r) => r.activity === a))} trends={TRENDS.filter((t) => shown.some((r) => r.trend === t))} />
            <span className="muted">{MAP_LEGEND_NOTE}</span>
            <details>
              <summary>Todos los colores</summary>
              <LegendItems activities={ACTIVITIES} trends={TRENDS} />
              <span className="muted">La trama indica la tendencia de fuerza del ejercicio de referencia.</span>
            </details>
          </div>
        )}
        {(highlighted || coverage) && (
          <div className="map-legend" role="note">
            {highlighted ? (
              <>
                <strong>{highlighted.name.es}</strong>
                <span className="swatch swatch-primary" aria-hidden="true" /> Principal
                <span className="swatch swatch-secondary" aria-hidden="true" /> Secundario
                <button type="button" className="link-text" onClick={() => setHighlightId(null)}>
                  Quitar resaltado
                </button>
              </>
            ) : (
              <>
                <span className="swatch swatch-covered" aria-hidden="true" /> Cubierto
                <span className="swatch swatch-secondary" aria-hidden="true" /> Solo secundario
                <span className="swatch swatch-none" aria-hidden="true" /> Sin cubrir
              </>
            )}
            <span className="muted">Indica participación funcional, no activación medida (EMG).</span>
          </div>
        )}
        <p className="map-hint muted">{inspectOnly ? "Toca un músculo para ver sus datos y sus ejercicios." : "Toca un músculo para elegirlo o quitarlo."}</p>
        {saveError && (
          <p className="banner banner-error" role="alert">
            {saveError}
          </p>
        )}
      </section>

      {active && (
        <MusclePanel
          region={active}
          catalog={catalog}
          selected={selected.has(active.id)}
          onToggle={() => toggleOne(active.id)}
          onClose={() => setActiveId(null)}
          exercises={panelExercises}
          coverage={panelCoverage}
          highlightId={highlightId}
          onHighlight={setHighlightId}
          onOpenLibrary={() => props.onOpenLibrary?.(active.muscle_id)}
          metrics={props.renderMetrics?.(active)}
        />
      )}
    </div>
  );
}
