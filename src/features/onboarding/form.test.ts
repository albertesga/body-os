import { describe, expect, it } from "vitest";
import { PROFILE } from "../../test/fixtures";
import { emptyForm, formFromProfile, parseDecimal, toggleGoal, toInput, validateAll, validateStep } from "./form";

describe("onboarding form", () => {
  it("parses decimals with comma or dot", () => {
    expect(parseDecimal("74,5")).toBe(74.5);
    expect(parseDecimal(" 178 ")).toBe(178);
    expect(parseDecimal("")).toBeNaN();
    expect(parseDecimal("1e3")).toBeNaN();
  });

  it("converts to SI units", () => {
    const f = { ...formFromProfile(PROFILE), heightCm: "178", weightKg: "74,5", waistCm: "82", preferredMin: "60", maxMin: "90" };
    const input = toInput(f);
    expect(input.height_m).toBe(1.78);
    expect(input.body_mass_kg).toBe(74.5);
    expect(input.waist_circumference_m).toBe(0.82);
    expect(input.preferred_session_duration_s).toBe(3600);
    expect(input.max_session_duration_s).toBe(5400);
  });

  it("round-trips a stored profile", () => {
    const f = formFromProfile(PROFILE);
    expect(validateAll(f)).toBeNull();
    const input = toInput(f);
    expect(input.height_m).toBe(PROFILE.height_m);
    expect(input.waist_circumference_m).toBe(PROFILE.waist_circumference_m);
  });

  it("leaves optional fields empty as null", () => {
    const input = toInput({ ...formFromProfile(PROFILE), sex: "", waistCm: "" });
    expect(input.sex).toBeNull();
    expect(input.waist_circumference_m).toBeNull();
  });

  it("rejects out-of-range values like Rust", () => {
    const f = { ...formFromProfile(PROFILE), age: "15", heightCm: "251", weightKg: "29", waistCm: "39" };
    const e = validateStep("profile", f);
    expect(Object.keys(e).sort()).toEqual(["age", "heightCm", "waistCm", "weightKg"]);
  });

  it("requires preferred <= max session duration", () => {
    const e = validateStep("availability", { ...formFromProfile(PROFILE), preferredMin: "120", maxMin: "60" });
    expect(e.preferredMin).toMatch(/no puede superar/);
  });

  it("keeps the primary goal consistent", () => {
    let f = toggleGoal(emptyForm(), "strength");
    expect(f.primaryGoal).toBe("strength");
    f = toggleGoal(f, "mobility");
    expect(f.primaryGoal).toBe("strength");
    f = toggleGoal(f, "strength");
    expect(f.goals).toEqual(["mobility"]);
    expect(f.primaryGoal).toBe("");
    expect(validateStep("goals", f).primaryGoal).toBeDefined();
  });
});
