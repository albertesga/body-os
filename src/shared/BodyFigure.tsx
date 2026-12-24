// The body from the front and from behind with some muscles painted in the colour of their
// zone. It says which ones, never how much: no amount changes the drawing.
import { GEOMETRY, HEAD, MIDLINE_X, mirroredOutline, SILHOUETTE_LEFT, smoothClosedPath, VIEWBOX } from "../features/body-map/geometry";
import { zoneOfMuscle } from "./zones";

const SILHOUETTE_PATH = smoothClosedPath(mirroredOutline(SILHOUETTE_LEFT, MIDLINE_X), 0.7);
const MIRROR = `translate(${VIEWBOX.width} 0) scale(-1 1)`;

export type FigureRegion = { region_id: string; muscle_id: string };

/** `painted` are the regions in colour; `idle` the rest of the drawn ones, in grey. */
export function BodyFigure(props: { painted: FigureRegion[]; idle?: FigureRegion[]; label: string }) {
  const zones = new Map(props.painted.map((r) => [r.region_id, zoneOfMuscle(r.muscle_id)] as const));
  const idle = new Set((props.idle ?? []).map((r) => r.region_id));
  return (
    <div className="bodies" role="img" aria-label={props.label}>
      {(["anterior", "posterior"] as const).map((view) => (
        <svg key={view} viewBox={`0 0 ${VIEWBOX.width} ${VIEWBOX.height}`} aria-hidden="true">
          <g className="silhouette">
            <ellipse cx={HEAD.cx} cy={HEAD.cy} rx={HEAD.rx} ry={HEAD.ry} />
            <path d={SILHOUETTE_PATH} />
          </g>
          {GEOMETRY[view].shapes
            .filter((s) => zones.has(s.regionId) || idle.has(s.regionId))
            .map((s, i) => {
              const d = smoothClosedPath(s.points);
              return (
                <g key={`${s.regionId}-${i}`} className="figure-muscle" data-zone={zones.get(s.regionId)}>
                  <path d={d} />
                  {s.mirror !== false && <path d={d} transform={MIRROR} />}
                </g>
              );
            })}
        </svg>
      ))}
    </div>
  );
}
