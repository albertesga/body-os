import type { Pt } from "./types";

/**
 * Viewer-left half of the body outline, from the neck down the arm and back up the
 * inner arm, the torso and the leg to the midline. Shared by both views.
 * Proportions follow a ~7.5-head adult figure; schematic, not a medical reference.
 */
export const SILHOUETTE_LEFT: readonly Pt[] = [
  [184, 110], [182, 138], [170, 151], [142, 159], [116, 167], [100, 180], [92, 204],
  [89, 240], [87, 282], [83, 322], [77, 362], [71, 402], [66, 440], [62, 470],
  [57, 498], [58, 528], [68, 542], [78, 532], [80, 500], [84, 470], [92, 432],
  [100, 392], [107, 350], [112, 306], [117, 266], [121, 300], [126, 340], [130, 380],
  [128, 410], [124, 444], [126, 486], [130, 542], [134, 598], [139, 642], [137, 690],
  [141, 742], [147, 792], [151, 832], [146, 852], [150, 870], [187, 870], [187, 852],
  [182, 830], [180, 790], [178, 742], [180, 692], [182, 646], [186, 600], [192, 540],
  [198, 492], [200, 488],
];

export const HEAD = { cx: 200, cy: 66, rx: 37, ry: 47 } as const;
