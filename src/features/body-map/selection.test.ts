import { describe, expect, it } from "vitest";
import { applyActivation } from "./selection";

const s = (...ids: string[]) => new Set(ids);

describe("applyActivation", () => {
  it("single mode keeps only the last region", () => {
    expect(applyActivation(s("quadriceps"), "hamstrings", "single", false)).toEqual(s("hamstrings"));
    expect(applyActivation(s("hamstrings"), "hamstrings", "single", false)).toEqual(s());
  });
  it("multi mode toggles", () => {
    const a = applyActivation(s(), "quadriceps", "multi", false);
    const b = applyActivation(a, "hamstrings", "multi", false);
    expect(b).toEqual(s("quadriceps", "hamstrings"));
    expect(applyActivation(b, "quadriceps", "multi", false)).toEqual(s("hamstrings"));
  });
  it("modifier adds in single mode", () => {
    expect(applyActivation(s("quadriceps"), "soleus", "single", true)).toEqual(s("quadriceps", "soleus"));
  });
});
