import { describe, expect, it } from "vitest";
import { durationText, hourText, parseHour, weekTitle } from "./dates";

describe("week texts", () => {
  it("writes and reads hours", () => {
    expect([hourText(0), hourText(1105), hourText(1440)]).toEqual(["00:00", "18:25", "24:00"]);
    expect([parseHour("18:25"), parseHour("07:05:00"), parseHour("")]).toEqual([1105, 425, null]);
  });
  it("writes durations", () => {
    expect([15, 60, 90, 0].map(durationText)).toEqual(["15 min", "1 h", "1 h 30 min", "0 min"]);
  });
  it("names the week, with both months when it crosses one", () => {
    expect(weekTitle("2026-12-07")).toBe("Semana del 7 al 13 de diciembre");
    expect(weekTitle("2026-12-28")).toBe("Semana del 28 de diciembre al 3 de enero");
  });
});
