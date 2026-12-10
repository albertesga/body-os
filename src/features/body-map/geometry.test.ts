import { describe, expect, it } from "vitest";
import { CATALOG } from "../../test/fixtures";
import { GEOMETRY, smoothClosedPath } from "./geometry";

describe("body map geometry ↔ anatomy catalog", () => {
  const regions = new Map(CATALOG.regions.map((r) => [r.id, r]));

  it("every interactive shape points to a catalog region declared in that view", () => {
    for (const g of Object.values(GEOMETRY)) {
      for (const s of g.shapes) {
        const r = regions.get(s.regionId);
        expect(r, `${s.regionId} not in catalog`).toBeDefined();
        expect(r!.views, `${s.regionId} drawn in ${g.view}`).toContain(g.view);
      }
    }
  });

  it("every catalog region has a shape in each view it declares", () => {
    for (const r of CATALOG.regions) {
      for (const v of r.views) {
        expect(GEOMETRY[v].shapes.some((s) => s.regionId === r.id), `${r.id} missing in ${v}`).toBe(true);
      }
    }
  });

  it("builds closed paths and refuses degenerate shapes", () => {
    expect(smoothClosedPath([[0, 0], [10, 0], [5, 8]])).toMatch(/^M0,0 C.* Z$/);
    expect(() => smoothClosedPath([[0, 0], [1, 1]])).toThrow();
  });
});
