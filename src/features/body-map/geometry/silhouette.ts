import geometry from "../../../../data/anatomy/body-map-geometry.json";
import { toPts } from "./shared";
import type { Pt } from "./types";

/**
 * Viewer-left half of the body outline, from the neck down the arm and back up the
 * inner arm, the torso and the leg to the midline. Shared by both views.
 * Proportions follow a ~7.5-head adult figure; schematic, not a medical reference.
 */
export const SILHOUETTE_LEFT: readonly Pt[] = toPts(geometry.silhouette_left);

export const HEAD = geometry.head;
