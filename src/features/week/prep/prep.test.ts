import { describe, expect, it } from "vitest";
import type { PlanIsland } from "../../../ipc/bindings/PlanIsland";
import type { PlanTheme } from "../../../ipc/bindings/PlanTheme";
import { prepDue, prepWeek, repeatable, suggestionsFor, suggestedTheme } from "./prep";

const theme = (id: number, name: string, o: Partial<PlanTheme> = {}): PlanTheme => ({ id, key: null, name, color: "ink", weekly_goal_min: null, archived: false, ...o });
const island = (o: Partial<PlanIsland> = {}): PlanIsland => ({ id: 1, date: "2026-12-08", start_min: 600, duration_min: 60, theme_id: 1, title: "Piano", note: null, done: true, session: null, ...o });

describe("which week is prepared", () => {
  it("goes to the next one on Sunday, keeps a future one and never goes back", () => {
    expect(prepWeek("2026-12-13", "2026-12-07")).toBe("2026-12-14");
    expect(prepWeek("2026-12-09", "2026-12-07")).toBe("2026-12-07");
    expect(prepWeek("2026-12-09", "2026-12-21")).toBe("2026-12-21");
    expect(prepWeek("2026-12-09", "2026-11-30")).toBe("2026-12-07");
  });
  it("is offered on Sunday from 15:00 and on Monday until 15:00", () => {
    expect([prepDue("2026-12-13", 899), prepDue("2026-12-13", 900)]).toEqual([null, "2026-12-14"]);
    expect([prepDue("2026-12-14", 899), prepDue("2026-12-14", 900)]).toEqual(["2026-12-14", null]);
    expect(prepDue("2026-12-15", 600)).toBeNull();
  });
});

describe("what can be repeated", () => {
  const themes = [theme(1, "Música"), theme(2, "Viejo", { archived: true })];
  const plan = { islands: [] as PlanIsland[], themes };
  it("moves own islands seven days, as pending", () => {
    expect(repeatable([island()], plan, "2026-12-14")).toEqual([island({ date: "2026-12-15", done: false })]);
  });
  it("leaves out sessions, archived themes, past days and what is already there", () => {
    const session = { calendar_entry_id: 3, kind: "sport" as const, status: "pending" as const, movable: true };
    expect(repeatable([island({ session }), island({ theme_id: 2 })], plan, "2026-12-14")).toEqual([]);
    expect(repeatable([island()], plan, "2026-12-16")).toEqual([]);
    expect(repeatable([island()], { ...plan, islands: [island({ id: 9, date: "2026-12-15" })] }, "2026-12-14")).toEqual([]);
    expect(repeatable([island(), island({ id: 2 })], plan, "2026-12-14")).toHaveLength(1);
  });
});

it("finds the theme of a suggestion, or the name of a new one, and never brings back an archived one", () => {
  const music = suggestionsFor(false).find((s) => s.name === "Música")!;
  const family = suggestionsFor(false).find((s) => s.name === "Familia")!;
  expect(suggestedTheme(music, [])).toBe("Música");
  expect(suggestedTheme(music, [theme(7, "música")])).toBe(7);
  expect(suggestedTheme(music, [theme(7, "Música", { archived: true })])).toBeUndefined();
  expect(suggestedTheme(family, [theme(4, "Los míos", { key: "family" })])).toBe(4);
  expect(suggestedTheme(family, [])).toBeUndefined();
});
