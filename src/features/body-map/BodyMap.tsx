// Interactive SVG body map. Every muscle region is its own focusable element that
// references a catalog id; the drawing holds no anatomical data.
import { memo, useMemo, useRef, type KeyboardEvent, type PointerEvent } from "react";
import type { BodyView } from "../../ipc/bindings/BodyView";
import type { Coverage } from "../../ipc/bindings/Coverage";
import type { MuscleRegion } from "../../ipc/bindings/MuscleRegion";
import type { RegionStatus } from "../../ipc/bindings/RegionStatus";
import { ACTIVITY_LABELS, TREND_LABELS } from "../dashboard/labels";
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

const COVERAGE_TEXT: Record<Coverage, string> = { covered: "cubierto", "secondary-only": "solo secundario", none: "sin cubrir" };

export type RegionEvent = { id: string; additive: boolean };

type Props = {
  view: BodyView;
  regions: ReadonlyMap<string, MuscleRegion>;
  selected: ReadonlySet<string>;
  activeId: string | null;
  showDeep: boolean;
  /** Muscles of the chosen exercise by participation (muscle ids). Functional role, not activation. */
  highlight?: ReadonlyMap<string, "primary" | "secondary">;
  /** Coverage mode: muscle id → coverage of the current exercise selection. */
  coverage?: ReadonlyMap<string, Coverage>;
  /** Performance layer: region id → state of the user's data (never size or activation). */
  performance?: ReadonlyMap<string, RegionStatus>;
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
      data-highlight={p.highlight ? "" : undefined}
      data-coverage-mode={p.coverage ? "" : undefined}
      data-performance-mode={p.performance ? "" : undefined}
    >
      <defs>
        <clipPath id="body-clip">
          <path d={SILHOUETTE_PATH} />
          <ellipse cx={HEAD.cx} cy={HEAD.cy} rx={HEAD.rx} ry={HEAD.ry} />
        </clipPath>
        <pattern id="hatch-secondary" width="7" height="7" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <rect width="7" height="7" fill="var(--part-secondary-bg)" />
          <line x1="0" y1="0" x2="0" y2="7" stroke="var(--part-secondary)" strokeWidth="3" />
        </pattern>
        {/* Strength trend textures: drawn over the activity fill, so neither depends on color alone. */}
        <pattern id="trend-improving" width="8" height="8" patternUnits="userSpaceOnUse" patternTransform="rotate(-45)">
          <line x1="0" y1="0" x2="0" y2="8" stroke="var(--trend-ink)" strokeWidth="3" />
        </pattern>
        <pattern id="trend-stalled" width="8" height="8" patternUnits="userSpaceOnUse">
          <line x1="0" y1="4" x2="8" y2="4" stroke="var(--trend-ink)" strokeWidth="3" />
        </pattern>
        <pattern id="trend-insufficient" width="9" height="9" patternUnits="userSpaceOnUse">
          <circle cx="4.5" cy="4.5" r="2" fill="var(--trend-ink)" />
        </pattern>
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
            const part = p.highlight?.get(region.muscle_id);
            const cov = p.coverage?.get(region.muscle_id);
            const perf = p.performance?.get(id);
            const extra = part
              ? `, participa como ${part === "primary" ? "principal" : "secundario"}`
              : cov
                ? `, cobertura: ${COVERAGE_TEXT[cov]}`
                : perf
                  ? `, ${ACTIVITY_LABELS[perf.activity].toLowerCase()}${perf.trend ? `, 1RM estimado del ejercicio de referencia: ${TREND_LABELS[perf.trend].toLowerCase()}` : ""}`
                  : "";
            const label = `${region.common_name.es} (${region.anatomical_name})${extra}`;
            return (
              <g
                key={id}
                className="region"
                data-region-id={id}
                data-layer={region.layer}
                data-selected={isSelected || undefined}
                data-active={p.activeId === id || undefined}
                data-part={part}
                data-coverage={cov}
                data-activity={perf?.activity}
                data-trend={perf?.trend ?? undefined}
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
                      {perf?.trend && (
                        <g className="trend-overlay" data-trend={perf.trend} aria-hidden="true">
                          <path d={d} />
                          {s.mirror !== false && <path d={d} transform={MIRROR} />}
                        </g>
                      )}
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
