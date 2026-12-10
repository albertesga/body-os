import { describe, expect, it } from "vitest";
import { addDays, addMonths, dayLabel, monthGrid, todayIso, weekStart } from "./dates";

describe("civil dates", () => {
  it("does day arithmetic across months and years", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2024-02-28", 1)).toBe("2024-02-29");
    expect(addMonths("2026-12-10", 1)).toBe("2027-01-01");
  });

  it("finds the Monday of the week", () => {
    expect(weekStart("2026-12-10")).toBe("2026-12-07");
    expect(weekStart("2027-01-03")).toBe("2026-12-28");
    expect(weekStart("2026-12-07")).toBe("2026-12-07");
  });

  it("builds a month grid of whole weeks", () => {
    const g = monthGrid("2026-12-10");
    expect(g[0]).toBe("2026-11-30");
    expect(g.length % 7).toBe(0);
    expect(g.at(-1)).toBe("2027-01-03");
  });

  it("formats local days", () => {
    expect(dayLabel("2026-12-10")).toBe("jueves 10");
    expect(todayIso(new Date(2026, 11, 10, 23, 30))).toBe("2026-12-10");
  });
});
