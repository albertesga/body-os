import geometry from "../../../../data/anatomy/body-map-geometry.json";
import { toView } from "./shared";
import type { ViewGeometry } from "./types";

/** Anterior view, viewer-left half (the subject's right side), mirrored. */
export const ANTERIOR: ViewGeometry = toView("anterior", geometry.views.anterior);
