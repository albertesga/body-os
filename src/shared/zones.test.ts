import { describe, expect, it } from "vitest";
import flow from "../app/flow.css?raw";
import css from "../app/styles.css?raw";
import { E1RM_COLOR, LOAD_COLOR } from "../features/history/ProgressChart";
import { CATALOG, EXERCISES } from "../test/fixtures";
import { contrast, zoneOf, zoneOfMuscle, ZONE_COLORS, ZONES } from "./zones";

const token = (name: string) => new RegExp(`--${name}: (#[0-9a-f]{6});`).exec(css)?.[1] ?? "";

describe("zones", () => {
  it("reads every zone colour with AA contrast and matches the stylesheet", () => {
    for (const z of ZONES) {
      const { bg, on } = ZONE_COLORS[z];
      expect(contrast(bg, on), z).toBeGreaterThanOrEqual(4.5);
      expect(token(z)).toBe(bg);
      expect(css).toContain(`[data-zone="${z}"] { --z: var(--${z}); --on: ${on}; }`);
    }
  });

  it("keeps text tokens and chart colours readable", () => {
    for (const t of ["text", "text-dim", "text-faint", "danger", "ok", "part-secondary", "muscle-deep"])
      expect(contrast(token(t), token("bg")), t).toBeGreaterThanOrEqual(4.5);
    for (const t of ["text-dim", "text-faint"]) expect(contrast(token(t), token("bg-elev-2")), t).toBeGreaterThanOrEqual(4.5);
    for (const c of [LOAD_COLOR, E1RM_COLOR]) expect(contrast(c, "#ffffff")).toBeGreaterThanOrEqual(3);
  });

  it("stops the drawings when the system asks for less motion", () => {
    const calm = flow.slice(flow.indexOf("@media (prefers-reduced-motion: reduce)"));
    expect(calm).toMatch(/\.art\[data-moving\] \.art-frame:nth-child\(n\) \{ position: relative; opacity: 1; \}/);
    expect(css).toMatch(/prefers-reduced-motion: reduce\) \{\s+\*[^}]+animation: none !important/);
  });

  it("groups exercises by pattern, or by their first primary muscle", () => {
    const zone = (id: string) => zoneOf(EXERCISES.exercises.find((e) => e.id === id)!);
    expect(zone("barbell-back-squat")).toBe("legs");
    expect(zone("barbell-bench-press")).toBe("push");
    expect(zone("pull-up")).toBe("pull");
    expect(zone("front-plank")).toBe("core");
    expect(zone("dumbbell-lateral-raise")).toBe("push");
    // Mobility and jumps are zones of their own, whatever they move.
    expect(zone("wall-calf-stretch")).toBe("mobility");
    expect(zone("box-jump")).toBe("plyo");
    expect(zone("plyometric-push-up")).toBe("plyo");
  });

  it("knows the zone of every muscle of the anatomy catalog", () => {
    const ids = [...new Set(CATALOG.regions.map((r) => r.muscle_id))];
    const legs = ids.filter((id) => zoneOfMuscle(id) === "legs");
    expect(legs).toContain("quadriceps");
    expect(zoneOfMuscle("latissimus-dorsi")).toBe("pull");
    // Unknown muscles fall back to core: only trunk muscles may do so.
    expect(ids.filter((id) => zoneOfMuscle(id) === "core").sort()).toEqual(["erector-spinae", "obliques", "rectus-abdominis", "transversus-abdominis"]);
  });
});
