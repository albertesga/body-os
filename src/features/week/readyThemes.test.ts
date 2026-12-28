import { expect, it } from "vitest";
import type { PlanTheme } from "../../ipc/bindings/PlanTheme";
import { freeColor, newThemeColor, readyThemes } from "./readyThemes";

const theme = (name: string, color: PlanTheme["color"], archived = false): PlanTheme => ({ id: 1, key: null, name, color, weekly_goal_min: null, archived });
const BUILT_IN = [theme("Cuerpo", "red"), theme("Comida", "green"), theme("Aprender", "blue"), theme("Familia", "yellow")];

it("offers Trabajo and Personal, each with its colour, until they exist", () => {
  expect(readyThemes(BUILT_IN)).toEqual([{ name: "Trabajo", color: "violet" }, { name: "Personal", color: "brown" }]);
  expect(readyThemes([...BUILT_IN, theme("trabajo", "ink")]).map((t) => t.name)).toEqual(["Personal"]);
  expect(readyThemes([...BUILT_IN, theme("Trabajo", "violet", true)]).map((t) => t.name)).toEqual(["Personal"]);
});

it("gives them a free colour when another theme has theirs", () => {
  expect(readyThemes([...BUILT_IN, theme("Música", "violet")])).toEqual([{ name: "Trabajo", color: "ink" }, { name: "Personal", color: "brown" }]);
  expect(readyThemes([...BUILT_IN, theme("Música", "violet"), theme("Casa", "ink")])[0]).toEqual({ name: "Trabajo", color: "brown" });
  // None left: its own.
  expect(readyThemes([...BUILT_IN, theme("Música", "violet"), theme("Casa", "ink"), theme("Ocio", "brown")])[0]).toEqual({ name: "Trabajo", color: "violet" });
});

it("keeps their colours for them while there are others", () => {
  expect(freeColor(BUILT_IN)).toBe("ink");
  expect(freeColor([...BUILT_IN, theme("Trabajo", "violet")])).toBe("ink");
  expect(freeColor([...BUILT_IN, theme("Casa", "ink")])).toBe("violet");
  expect(newThemeColor("Personal", BUILT_IN)).toBe("brown");
  expect(newThemeColor("Música", BUILT_IN)).toBe("ink");
});
