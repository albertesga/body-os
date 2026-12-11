// Screenshots of every screen of the preview: node preview/capture.mjs <outDir> [baseUrl]
// Needs the preview server running (npm run preview:demo).
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
// Playwright is not a project dependency: use the global install.
const { chromium } = require(process.env.PLAYWRIGHT_PATH ?? "playwright");
import { mkdirSync } from "node:fs";

const out = process.argv[2] ?? "preview-shots";
const base = process.argv[3] ?? "http://localhost:5199/preview/index.html";
const NAV = ["Inicio", "Ejercicios", "Plan", "Calendario", "Entrenar", "Historial", "Evaluación", "Objetivos", "Informes", "Recomendaciones", "Ajustes"];
mkdirSync(out, { recursive: true });
const browser = await chromium.launch();
const errors = [];
for (const width of [1440, 900]) {
  const page = await browser.newPage({ viewport: { width, height: 900 }, deviceScaleFactor: 1 });
  page.on("console", (m) => m.type() === "error" && errors.push(`${width} ${m.text()}`));
  page.on("pageerror", (e) => errors.push(`${width} ${e.message}`));
  await page.goto(`${base}?onboarding`);
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}/onboarding-${width}.png`, fullPage: true });
  await page.goto(`${base}?empty`);
  await page.waitForTimeout(600);
  await page.screenshot({ path: `${out}/empty-home-${width}.png`, fullPage: true });
  await page.goto(base);
  await page.waitForTimeout(800);
  for (const [i, name] of NAV.entries()) {
    const nav = page.getByRole("navigation", { name: "Principal" });
    await nav.getByRole("button", { name, exact: true }).or(nav.getByRole("link", { name, exact: true })).first().click();
    await page.waitForTimeout(700);
    const slug = name.normalize("NFD").replace(/\p{Diacritic}/gu, "").toLowerCase();
    await page.screenshot({ path: `${out}/${String(i).padStart(2, "0")}-${slug}-${width}.png`, fullPage: true });
  }
  await page.close();
}
await browser.close();
console.log(errors.length ? errors.join("\n") : "no console errors");
