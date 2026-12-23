// The body as a filter: both views, each muscle a toggle in the colour of its zone.
import type { AnatomyCatalog } from "../../ipc/bindings/AnatomyCatalog";
import { zoneOfMuscle } from "../../shared/zones";
import { GEOMETRY, HEAD, MIDLINE_X, mirroredOutline, SILHOUETTE_LEFT, smoothClosedPath, VIEWBOX } from "../body-map/geometry";
import { muscleLabel } from "./labels";

const SILHOUETTE_PATH = smoothClosedPath(mirroredOutline(SILHOUETTE_LEFT, MIDLINE_X), 0.7);
const MIRROR = `translate(${VIEWBOX.width} 0) scale(-1 1)`;

export function MuscleFilterMap(props: { catalog: AnatomyCatalog; muscle: string | null; onPick: (muscleId: string) => void }) {
  const muscleOf = new Map(props.catalog.regions.filter((r) => !r.deprecated && r.layer === "superficial").map((r) => [r.id, r.muscle_id]));
  return (
    <div className="bodies" role="group" aria-label="Filtrar por músculo">
      {(["anterior", "posterior"] as const).map((view) => {
        const byMuscle = new Map<string, string[]>();
        for (const s of GEOMETRY[view].shapes) {
          const m = muscleOf.get(s.regionId);
          if (!m) continue;
          const d = smoothClosedPath(s.points);
          byMuscle.set(m, [...(byMuscle.get(m) ?? []), d, ...(s.mirror !== false ? [`mirror:${d}`] : [])]);
        }
        return (
          <svg key={view} viewBox={`0 0 ${VIEWBOX.width} ${VIEWBOX.height}`}>
            <g className="silhouette" aria-hidden="true">
              <ellipse cx={HEAD.cx} cy={HEAD.cy} rx={HEAD.rx} ry={HEAD.ry} />
              <path d={SILHOUETTE_PATH} />
            </g>
            {[...byMuscle].map(([m, paths]) => (
              <g
                key={m}
                className="muscle-filter"
                role="button"
                tabIndex={0}
                data-zone={zoneOfMuscle(m)}
                aria-pressed={props.muscle === m}
                aria-label={`${muscleLabel(m)}, vista ${view}`}
                onClick={() => props.onPick(m)}
                onKeyDown={(e) => {
                  if (e.key !== "Enter" && e.key !== " ") return;
                  e.preventDefault();
                  props.onPick(m);
                }}
              >
                <title>{muscleLabel(m)}</title>
                {paths.map((p, i) => (p.startsWith("mirror:") ? <path key={i} d={p.slice(7)} transform={MIRROR} /> : <path key={i} d={p} />))}
              </g>
            ))}
          </svg>
        );
      })}
    </div>
  );
}
