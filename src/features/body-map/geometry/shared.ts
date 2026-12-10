import type { BodyView } from "../../../ipc/bindings/BodyView";
import type { Pt, RegionShape, ViewGeometry } from "./types";

// The geometry lives in data/anatomy/body-map-geometry.json, shared with the PDF
// report renderer in Rust (one drawing, no copies).
type JsonShape = { region_id: string; points: number[][]; mirror?: boolean };

export const toPts = (points: number[][]): Pt[] => points.map((p) => [p[0]!, p[1]!] as const);

export function toView(view: BodyView, shapes: JsonShape[]): ViewGeometry {
  return {
    view,
    shapes: shapes.map(
      (s): RegionShape => ({
        regionId: s.region_id,
        points: toPts(s.points),
        ...(s.mirror === undefined ? {} : { mirror: s.mirror }),
      }),
    ),
  };
}
