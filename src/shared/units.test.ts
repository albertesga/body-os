import { describe, expect, it } from "vitest";
import { formatDelta, formatDuration, formatLoad, parseNumber, toDisplay } from "./units";

describe("units", () => {
  it("shows stored kg in pounds and kilograms without false decimals", () => {
    expect(toDisplay(61.235, "lb")).toBe(135);
    expect(toDisplay(61.235, "kg")).toBe(61.25);
    expect(formatLoad(61.235, "kg")).toBe("61,25 kg");
    expect(formatLoad(100, "lb")).toBe("220,5 lb");
    expect(formatLoad(null, "kg")).toBe("—");
  });

  it("formats deltas, durations and parses decimal commas", () => {
    expect(formatDelta(7.5, "kg")).toBe("+7,5 kg");
    expect(formatDelta(-2, "reps")).toBe("−2 reps");
    expect(formatDuration(150)).toBe("2:30");
    expect(parseNumber("62,5")).toBe(62.5);
    expect(parseNumber("")).toBeNull();
    expect(parseNumber("abc")).toBeUndefined();
  });
});
