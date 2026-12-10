import geometry from "../../../../data/anatomy/body-map-geometry.json";
import { toView } from "./shared";
import type { ViewGeometry } from "./types";

/** Posterior view, viewer-left half (the subject's left side), mirrored. */
export const POSTERIOR: ViewGeometry = toView("posterior", geometry.views.posterior);
