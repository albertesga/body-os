import { describe, expect, it } from "vitest";
import type { SelectionEntry } from "../../ipc/bindings/SelectionEntry";
import { addEntry, removeEntry, setAlternativeFor, setRole } from "./selectionEdit";

const e = (id: string, role: SelectionEntry["role"], alt: string | null = null): SelectionEntry => ({ exercise_id: id, role, alternative_for: alt });

describe("selectionEdit", () => {
  it("adds as secondary by default and ignores duplicates", () => {
    const a = addEntry([], "leg-press");
    expect(a).toEqual([e("leg-press", "secondary")]);
    expect(addEntry(a, "leg-press")).toBe(a);
  });

  it("a new reference demotes the previous one to secondary", () => {
    const out = setRole([e("leg-press", "reference"), e("goblet-squat", "secondary")], "goblet-squat", "reference");
    expect(out).toEqual([e("leg-press", "secondary"), e("goblet-squat", "reference")]);
    expect(addEntry(out, "barbell-back-squat", "reference").filter((x) => x.role === "reference")).toHaveLength(1);
  });

  it("alternatives keep their target only while it is a non-alternative selected exercise", () => {
    const base = [e("barbell-back-squat", "reference"), e("goblet-squat", "alternative", "barbell-back-squat")];
    expect(removeEntry(base, "barbell-back-squat")).toEqual([e("goblet-squat", "alternative", null)]);
    expect(setAlternativeFor(base, "goblet-squat", "nope")[1]!.alternative_for).toBeNull();
    expect(setRole(base, "goblet-squat", "secondary")[1]!.alternative_for).toBeNull();
    expect(setRole(base, "barbell-back-squat", "alternative")[1]!.alternative_for).toBeNull();
  });
});
