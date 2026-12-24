import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useToday } from "./useToday";

afterEach(() => vi.useRealTimers());

describe("useToday", () => {
  it("changes by itself after midnight, unless the date is fixed", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 8, 23, 59, 50));
    const live = renderHook(() => useToday());
    const fixed = renderHook(() => useToday("2026-12-10"));
    expect(live.result.current).toBe("2026-12-08");
    act(() => void vi.advanceTimersByTime(10_000));
    expect(live.result.current).toBe("2026-12-09");
    expect(fixed.result.current).toBe("2026-12-10");
    // Woken up two days later.
    vi.setSystemTime(new Date(2026, 11, 11, 9));
    act(() => void vi.advanceTimersByTime(30_000));
    expect(live.result.current).toBe("2026-12-11");
  });
});
