// Interactive SVG body map. Every muscle region is its own focusable element that
// references a catalog id; the drawing holds no anatomical data.
import { memo, useMemo, useRef, type KeyboardEvent, type PointerEvent } from "react";
import type { BodyView } from "../../ipc/bindings/BodyView";
import type { MuscleRegion } from "../../ipc/bindings/MuscleRegion";
import {
  GEOMETRY,
  HEAD,
  MIDLINE_X,
  mirroredOutline,
  SILHOUETTE_LEFT,
  smoothClosedPath,
  VIEWBOX,
  type RegionShape,
} from "./geometry";

export type RegionEvent = { id: string; additive: boolean };

type Props = {
  view: BodyView;
  regions: ReadonlyMap<string, MuscleRegion>;
  selected: ReadonlySet<string>;
  activeId: string | null;
  showDeep: boolean;
  zoom: number;
  onActivate: (e: RegionEvent) => void;
  onHover: (id: string | null, at?: { x: number; y: number }) => void;
  /** Keyboard focus only: focus caused by a pointer press is ignored so the layout
   * does not shift between mousedown and mouseup (which would swallow the click). */
  onFocusRegion: (id: string, el: Element) => void;
  onBlurRegion: () => void;
};

const SILHOUETTE_PATH = smoothClosedPath(mirroredOutline(SILHOUETTE_LEFT, MIDLINE_X), 0.7);
const MIRROR = `translate(${VIEWBOX.width} 0) scale(-1 1)`;

/** Groups shapes by region, keeping first-appearance order (= focus order). */
function groupShapes(shapes: readonly RegionShape[]) {
  const byId = new Map<string, RegionShape[]>();
  for (const s of shapes) byId.set(s.regionId, [...(byId.get(s.regionId) ?? []), s]);
  return [...byId.entries()];
}

function moveFocus(from: Element, delta: number) {
  const svg = from.closest("svg");
  if (!svg) return;
  const items = [...svg.querySelectorAll<SVGGElement>("[data-region-id]")];
  const i = items.indexOf(from as SVGGElement);
  const next = items[(i + delta + items.length) % items.length];
  next?.focus();
}

export const BodyMap = memo(function BodyMap(p: Props) {
  const geometry = GEOMETRY[p.view];
  const grouped = useMemo(() => groupShapes(geometry.shapes), [geometry]);
  const visible = grouped.filter(([id]) => {
    const r = p.regions.get(id);
    return r && !r.deprecated && (r.layer === "superficial" || p.showDeep);
  });

  function onKeyDown(e: KeyboardEvent<SVGGElement>, id: string) {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      p.onActivate({ id, additive: e.shiftKey || e.metaKey || e.ctrlKey });
    } else if (e.key === "ArrowDown" || e.key === "ArrowRight") {
      e.preventDefault();
      moveFocus(e.currentTarget, 1);
    } else if (e.key === "ArrowUp" || e.key === "ArrowLeft") {
      e.preventDefault();
      moveFocus(e.currentTarget, -1);
    }
  }

  const hoverAt = (e: PointerEvent) => ({ x: e.clientX, y: e.clientY });
  const pointerDown = useRef(false);

  return (
    <svg
      className="body-map"
      viewBox={`0 0 ${VIEWBOX.width} ${VIEWBOX.height}`}
      preserveAspectRatio="xMidYMid meet"
      style={{ height: `${p.zoom * 100}%` }}
      role="group"
      aria-label={p.view === "anterior" ? "Mapa corporal, vista anterior" : "Mapa corporal, vista posterior"}
      data-view={p.view}
      data-deep={p.showDeep || undefined}
    >
      <defs>
        <clipPath id="body-clip">
          <path d={SILHOUETTE_PATH} />
          <ellipse cx={HEAD.cx} cy={HEAD.cy} rx={HEAD.rx} ry={HEAD.ry} />
        </clipPath>
        <radialGradient id="body-glow" cx="50%" cy="40%" r="60%">
          <stop offset="0%" stopColor="var(--map-glow)" stopOpacity="0.12" />
          <stop offset="100%" stopColor="var(--map-glow)" stopOpacity="0" />
        </radialGradient>
      </defs>
      <g key={p.view} className="body-view">
        <ellipse cx={200} cy={420} rx={190} ry={420} fill="url(#body-glow)" aria-hidden="true" />
        <g className="silhouette" aria-hidden="true">
          <ellipse cx={HEAD.cx} cy={HEAD.cy} rx={HEAD.rx} ry={HEAD.ry} />
          <path d={SILHOUETTE_PATH} />
        </g>
        <g clipPath="url(#body-clip)">
          {visible.map(([id, shapes]) => {
            const region = p.regions.get(id)!;
            const isSelected = p.selected.has(id);
            const label = `${region.common_name.es} (${region.anatomical_name})`;
            return (
              <g
                key={id}
                className="region"
                data-region-id={id}
                data-layer={region.layer}
                data-selected={isSelected || undefined}
                data-active={p.activeId === id || undefined}
                role="checkbox"
                aria-checked={isSelected}
                aria-label={label}
                tabIndex={0}
                onClick={(e) => p.onActivate({ id, additive: e.shiftKey || e.metaKey || e.ctrlKey })}
                onKeyDown={(e) => onKeyDown(e, id)}
                onPointerEnter={(e) => p.onHover(id, hoverAt(e))}
                onPointerMove={(e) => p.onHover(id, hoverAt(e))}
                onPointerLeave={() => p.onHover(null)}
                onPointerDown={() => (pointerDown.current = true)}
                onFocus={(e) => {
                  if (!pointerDown.current) p.onFocusRegion(id, e.currentTarget);
                  pointerDown.current = false;
                }}
                onBlur={p.onBlurRegion}
              >
                {shapes.map((s, i) => {
                  const d = smoothClosedPath(s.points);
                  return (
                    <g key={i}>
                      <path d={d} />
                      {s.mirror !== false && <path d={d} transform={MIRROR} />}
                    </g>
                  );
                })}
              </g>
            );
          })}
        </g>
        <line className="midline" x1={MIDLINE_X} x2={MIDLINE_X} y1={150} y2={470} aria-hidden="true" />
      </g>
    </svg>
  );
});
