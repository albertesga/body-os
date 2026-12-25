// The sheets are global, so a class of Comida or Aprender that Cuerpo also uses restyles its
// screens: `.goals` of Aprender once squeezed the detail of a goal into a column.
import { describe, expect, it } from "vitest";

const SHEETS = import.meta.glob<string>("./*.css", { query: "?raw", import: "default", eager: true });
/** The screens of Cuerpo; the week, today, the settings and the copies mix the modules. */
const SCREENS = import.meta.glob<string>(["./*.tsx", "../features/**/*.tsx", "!**/*.test.tsx", "!../features/{food,learn,week,today,settings,copies}/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});
const sheet = (name: string) => SHEETS[`./${name}.css`]!.replace(/\/\*[\s\S]*?\*\//g, "");

/** Every selector of a sheet, one by one. */
function selectors(css: string): string[] {
  return [...css.matchAll(/([^{}]+)\{/g)]
    .map((m) => m[1]!.trim())
    .filter((s) => !s.startsWith("@") && !/^(from|to|\d+%)/.test(s))
    // A comma inside `:not(…)` does not start another selector.
    .flatMap((s) => s.split(/,(?![^()]*\))/).map((x) => x.trim()));
}
const classesOf = (selector: string) => [...selector.replace(/\[[^\]]*\]/g, "").matchAll(/\.([a-z][\w-]*)/gi)].map((m) => m[1]!);

describe("styles", () => {
  const written = Object.values(SCREENS).flatMap((code) => [...code.matchAll(/className="([^"]+)"/g)].flatMap((m) => m[1]!.split(/\s+/)));
  const body = new Set([...[...selectors(sheet("styles")), ...selectors(sheet("flow"))].flatMap(classesOf), ...written]);

  it("reads the sheets and the screens", () => {
    expect(written.length).toBeGreaterThan(200);
    expect(body).toContain("goals");
  });

  it.each(["food", "learn"])("%s.css only styles its own classes", (name) => {
    const shared = selectors(sheet(name)).filter((s) => {
      const classes = classesOf(s);
      // An attribute of the module (its domain, its colour) already keeps the rule inside.
      return classes.length === 0 ? !s.startsWith("[data-") : classes.every((c) => body.has(c));
    });
    expect(shared, "rename the class or move the rule to the sheet of Cuerpo").toEqual([]);
  });
});
