import type { BodyView } from "../../../ipc/bindings/BodyView";

/** A point in the body map's coordinate system (viewBox 0 0 400 900). */
export type Pt = readonly [number, number];

/**
 * One drawn shape of a muscle region. Shapes are drawn for the viewer's left half
 * of the body and mirrored across x = 200, so both sides share the same region id.
 * Geometry only references catalog ids: it carries no anatomical data.
 */
export type RegionShape = {
  regionId: string;
  points: readonly Pt[];
  /** Mirror across the body midline (default true). */
  mirror?: boolean;
};

export type ViewGeometry = {
  view: BodyView;
  /** Regions in keyboard/focus order (top to bottom). */
  shapes: readonly RegionShape[];
};

export const VIEWBOX = { width: 400, height: 900 } as const;
export const MIDLINE_X = VIEWBOX.width / 2;
