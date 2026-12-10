import type { BodyView } from "../../../ipc/bindings/BodyView";
import { ANTERIOR } from "./anterior";
import { POSTERIOR } from "./posterior";
import type { ViewGeometry } from "./types";

export const GEOMETRY: Record<BodyView, ViewGeometry> = { anterior: ANTERIOR, posterior: POSTERIOR };
export { HEAD, SILHOUETTE_LEFT } from "./silhouette";
export { mirroredOutline, smoothClosedPath } from "./path";
export { MIDLINE_X, VIEWBOX } from "./types";
export type { Pt, RegionShape, ViewGeometry } from "./types";
