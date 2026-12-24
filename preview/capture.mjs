// Screenshots of every screen of the preview: node preview/capture.mjs <outDir> [baseUrl]
// Needs the preview server running (npm run preview:demo). WIDTHS and HEIGHT set the window
// ("1440,900" and 900 by default); ONLY takes a comma list of shot names.
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
// Playwright is not a project dependency: use the global install.
const { chromium } = require(process.env.PLAYWRIGHT_PATH ?? "playwright");
import { mkdirSync } from "node:fs";

const out = process.argv[2] ?? "preview-shots";
const base = process.argv[3] ?? "http://localhost:5199/preview/index.html";
const widths = (process.env.WIDTHS ?? "1440,900").split(",").map(Number);
const height = Number(process.env.HEIGHT ?? 900);
const only = process.env.ONLY?.split(",");
const nav = (name) => async (page) => page.locator(".sidebar").getByRole("button", { name, exact: true }).click();
const click = (name, o = {}) => async (page) => page.getByRole("button", { name, exact: true, ...o }).first().click();
const SHOTS = [
  ["onboarding", "?onboarding", []],
  ["today", "", []],
  ["today-empty", "?empty", []],
  ["today-active", "?active", []],
  ["guided", "?active", [click("Continuar")]],
  ["week", "", [nav("Semana")]],
  ["week-empty", "?empty", [nav("Semana")]],
  ["week-island", "", [nav("Semana"), click("Nueva isla")]],
  ["week-edit", "", [nav("Semana"), async (page) => page.getByRole("button", { name: /^Sesión A/ }).first().click()]],
  ["week-proposal", "", [nav("Semana"), click("Proponer horas")]],
  ["week-theme", "", [nav("Semana"), click("Añadir tema")]],
  ["plan", "", [nav("Plan")]],
  ["exercises", "", [nav("Ejercicios")]],
  ["exercise", "", [nav("Ejercicios"), click("Press de banca con barra Empuje")]],
  ["tutorial", "", [nav("Ejercicios"), click("Press de banca con barra Empuje"), click("Ver tutorial")]],
  ["goals", "", [nav("Objetivos")]],
  ["goal", "", [nav("Objetivos"), click("Abrir L-sit")]],
  ["challenge", "", [nav("Objetivos"), click("Front lever")]],
  ["progress", "", [nav("Progreso")]],
  ["progress-empty", "?empty", [nav("Progreso")]],
  ["body", "", [nav("Progreso"), click("Mi cuerpo")]],
  ["history", "", [nav("Progreso"), click("Historial")]],
  ["assessment", "", [nav("Progreso"), click("Medirte")]],
  ["reports", "", [nav("Progreso"), click("Informes")]],
  ["recommendations", "", [nav("Progreso"), click("Consejos")]],
  ["settings", "", [nav("Ajustes")]],
  ["settings-training", "", [nav("Ajustes"), click("Entrenamiento")]],
  ["imports", "", [nav("Ajustes"), click("Importar datos")]],
];
mkdirSync(out, { recursive: true });
const browser = await chromium.launch();
const errors = [];
for (const width of widths) {
  const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 1, reducedMotion: process.env.REDUCED ? "reduce" : "no-preference" });
  page.setDefaultTimeout(4000);
  let shot = "";
  page.on("console", (m) => m.type() === "error" && errors.push(`${shot} ${width} ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`${shot} ${width} ${e.message}`));
  for (const [name, query, steps] of SHOTS) {
    if (only && !only.includes(name)) continue;
    shot = name;
    try {
      await page.goto(`${base}${query}`);
      await page.waitForTimeout(400);
      for (const step of steps) {
        await step(page);
        await page.waitForTimeout(300);
      }
      await page.screenshot({ path: `${out}/${name}-${width}.png` });
      const wide = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
      if (wide) errors.push(`${name} ${width} horizontal scroll`);
    } catch (e) {
      errors.push(`${name} ${width} ${e.message.split("\n")[0]}`);
    }
  }
  await page.close();
}
await browser.close();
console.log(errors.length ? errors.join("\n") : "no console errors");
