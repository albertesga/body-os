import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent, type WheelEvent } from "react";
import { api, errorMessage } from "../../ipc/api";
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import type { BodyView } from "../../ipc/bindings/BodyView";
import { BodyMap, type RegionEvent } from "./BodyMap";
import { MusclePanel } from "./MusclePanel";
import { RegionList } from "./RegionList";
import { applyActivation, type SelectionMode } from "./selection";
import { useMuscleSelection } from "./useMuscleSelection";

const ZOOM_MIN = 1;
const ZOOM_MAX = 3;
const ZOOM_STEP = 0.25;
const clampZoom = (z: number) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));

type Tip = { id: string; x: number; y: number };

export function BodyMapScreen() {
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
  const stageRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.listMuscleRegions().then(setCatalog, (e) => setLoadError(errorMessage(e)));
  }, []);

  const regions = useMemo(() => new Map((catalog?.regions ?? []).map((r) => [r.id, r])), [catalog]);

  const activate = useCallback(
    ({ id, additive }: RegionEvent) => {
      update(applyActivation(selected, id, mode, additive));
      setActiveId(id);
    },
    [selected, mode, update],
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

  const active = activeId ? regions.get(activeId) : undefined;
  const tipRegion = tip ? regions.get(tip.id) : undefined;

  return (
    <div className="map-screen" data-panel={active ? "open" : undefined} data-list={listOpen ? "open" : undefined} onKeyDown={onKeyDown}>
      <div className="map-rail">
        <RegionList catalog={catalog} selected={selected} activeId={activeId} onToggle={toggleOne} onShow={showRegion} />
      </div>

      <section className="map-center" aria-label="Mapa corporal">
        <div className="map-toolbar" role="toolbar" aria-label="Controles del mapa">
          <button type="button" className="btn btn-ghost list-toggle" aria-expanded={listOpen} onClick={() => setListOpen((o) => !o)}>
            Músculos
          </button>
          <div className="segmented" role="radiogroup" aria-label="Vista">
            {(["anterior", "posterior"] as const).map((v) => (
              <button key={v} type="button" role="radio" aria-checked={view === v} onClick={() => v !== view && flipView()}>
                {v === "anterior" ? "Anterior" : "Posterior"}
              </button>
            ))}
          </div>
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
          <span className="selection-count" aria-live="polite">
            {selected.size} {selected.size === 1 ? "seleccionado" : "seleccionados"}
          </span>
          <button type="button" className="btn btn-ghost" disabled={selected.size === 0} onClick={() => update(new Set())}>
            Limpiar
          </button>
        </div>

        <div className="map-stage" ref={stageRef} onWheel={onWheel} data-zoomed={zoom > 1 || undefined}>
          <BodyMap
            view={view}
            regions={regions}
            selected={selected}
            activeId={activeId}
            showDeep={showDeep}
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
        <p className="map-hint muted">
          Clic para seleccionar · Mayús/Cmd + clic para añadir · Tab y flechas para moverte · Espacio para marcar · F cambia de vista
        </p>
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
        />
      )}
    </div>
  );
}
