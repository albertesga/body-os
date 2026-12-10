import type { Pt } from "./types";

/**
 * Closed Catmull-Rom spline through `points`, as an SVG path (cubic Béziers).
 * `tension` 0 = straight polygon, 1 = classic Catmull-Rom.
 */
export function smoothClosedPath(points: readonly Pt[], tension = 0.85): string {
  const n = points.length;
  if (n < 3) throw new Error("a shape needs at least 3 points");
  const p = (i: number): Pt => points[((i % n) + n) % n]!;
  const k = tension / 6;
  const r = (v: number) => Math.round(v * 10) / 10;
  let d = `M${r(p(0)[0])},${r(p(0)[1])}`;
  for (let i = 0; i < n; i++) {
    const [x0, y0] = p(i - 1);
    const [x1, y1] = p(i);
    const [x2, y2] = p(i + 1);
    const [x3, y3] = p(i + 2);
    const c1x = x1 + (x2 - x0) * k;
    const c1y = y1 + (y2 - y0) * k;
    const c2x = x2 - (x3 - x1) * k;
    const c2y = y2 - (y3 - y1) * k;
    d += ` C${r(c1x)},${r(c1y)} ${r(c2x)},${r(c2y)} ${r(x2)},${r(y2)}`;
  }
  return `${d} Z`;
}

/** Mirrors the viewer-left half outline into a full symmetric outline. */
export function mirroredOutline(leftHalf: readonly Pt[], midline: number): Pt[] {
  const right = [...leftHalf].reverse().map(([x, y]) => [2 * midline - x, y] as const);
  return [...leftHalf, ...right];
}
