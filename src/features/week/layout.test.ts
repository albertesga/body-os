import { describe, expect, it } from "vitest";
import { contrast } from "../../shared/zones";
import { firstMinute, layOut, slotAt, snap } from "./layout";
import { COLOR_IDS, THEME_COLORS } from "./palette";

const b = (id: string, start_min: number, duration_min = 60, date = "2026-12-11") => ({ id, date, start_min, duration_min });

describe("week layout", () => {
  it("opens at 06:00, or at the hour of an earlier island", () => {
    expect(firstMinute([])).toBe(360);
    expect(firstMinute([b("a", 315), b("b", 900)])).toBe(300);
  });

  it("puts overlapping islands side by side and marks them", () => {
    const r = layOut([b("late", 825), b("early", 810), b("apart", 885), b("alone", 1080)], "2026-12-07");
    const of = (id: string) => r.find((x) => x.id === id)!;
    expect(of("early")).toMatchObject({ day: 4, lane: 0, lanes: 2, overlaps: true });
    expect(of("late")).toMatchObject({ lane: 1, lanes: 2, overlaps: true });
    expect(of("alone")).toMatchObject({ lane: 0, lanes: 1, overlaps: false });
  });

  it("does not mark islands that only touch, and drops other weeks", () => {
    const r = layOut([b("a", 600), b("b", 660), b("x", 600, 60, "2026-12-14")], "2026-12-07");
    expect(r.map((x) => [x.id, x.lanes, x.overlaps])).toEqual([["a", 1, false], ["b", 1, false]]);
  });

  it("finds the slot under the pointer", () => {
    const area = { left: 100, top: 50, width: 700, height: 1080 };
    expect(slotAt(350, 50 + 750, area, 360)).toEqual({ day: 2, min: 1110 });
    expect(slotAt(99, 60, area, 360)).toBeNull();
    expect(slotAt(350, 60, { ...area, width: 0 }, 360)).toBeNull();
    expect([snap(1103), snap(1097)]).toEqual([1110, 1095]);
  });

  it("reads every theme colour with AA contrast", () => {
    for (const c of COLOR_IDS) expect(contrast(THEME_COLORS[c].bg, THEME_COLORS[c].on), c).toBeGreaterThanOrEqual(4.5);
  });
});
