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
const step = (name) => async (page) => page.getByRole("navigation", { name: "Pasos" }).getByRole("button", { name }).click();
const MUSIC = [click("Música"), ...["lunes 14", "miércoles 16", "viernes 18"].map((d) => async (page) => page.getByRole("checkbox", { name: d }).check())];
const WORK = ["Trabajo", "Personal"].flatMap((name, i) => [
  click(name),
  ...["lunes 14", "miércoles 16", "jueves 17"].map((d) => async (page) => page.getByRole("checkbox", { name: d }).check()),
  async (page) => page.getByRole("form", { name: "Añadir lo tuyo" }).getByLabel("Empieza").fill(i ? "13:00" : "09:00"),
  click("Añadir a la semana"),
  async (page) => page.waitForTimeout(400),
]);
const WORKSHOP = [nav("Camino"), async (page) => page.getByRole("button", { name: /^Producción musical/ }).click(), click("Ir a la sesión")];
const SHOTS = [
  ["onboarding", "?onboarding", []],
  ["today", "", []],
  ["today-empty", "?empty", []],
  ["today-active", "?active", []],
  ["today-bring", "?food=adopt&learn=adopt", []],
  ["guided", "?active", [click("Continuar")]],
  ["week", "", [nav("Semana")]],
  ["week-empty", "?empty", [nav("Semana")]],
  ["today-prep", "?sunday", []],
  ["prep-repeat", "?sunday", [click("Preparar la semana")]],
  ["prep-padel", "?sunday", [click("Preparar la semana"), step("Pádel")]],
  ["prep-own", "?sunday", [click("Preparar la semana"), step("Lo tuyo"), ...MUSIC]],
  ["prep-own-work", "?sunday", [click("Preparar la semana"), step("Lo tuyo"), ...WORK]],
  ["prep-own-added", "?sunday", [click("Preparar la semana"), step("Lo tuyo"), ...MUSIC, click("Añadir a la semana")]],
  ["prep-train", "?sunday", [click("Preparar la semana"), step("Entrenos")]],
  ["prep-study", "?sunday", [click("Preparar la semana"), step("Estudio")]],
  ["prep-meals", "?sunday", [click("Preparar la semana"), step("Comidas")]],
  ["prep-meals-off", "?sunday&empty", [click("Preparar la semana"), step("Comidas")]],
  ["prep-review", "?sunday", [click("Preparar la semana"), click(/^Repetir \d/), step("Lo tuyo"), ...MUSIC, click("Añadir a la semana"), step("Entrenos"), click("Proponer horas"), click("Aceptar"), step("Repaso")]],
  ["week-island", "", [nav("Semana"), click("Nueva isla")]],
  ["week-edit", "", [nav("Semana"), async (page) => page.getByRole("button", { name: /^Sesión A/ }).first().click()]],
  ["week-work", "", [nav("Semana"), click("Nueva isla"), async (page) => page.getByRole("radio", { name: "Trabajo" }).check()]],
  ["week-proposal", "", [nav("Semana"), click("Proponer horas")]],
  ["week-theme", "", [nav("Semana"), click("Añadir tema")]],
  ["week-meal", "", [nav("Semana"), async (page) => page.locator('[data-block^="meal-"]').nth(10).click()]],
  ["today-done", "", [async (page) => page.locator(".day-item").first().click()]],
  ["food-setup", "?food=off", [nav("Recetas")]],
  ["food-adopt", "?food=adopt", [nav("Recetas")]],
  ["recipes", "", [nav("Recetas")]],
  ["recipe", "", [nav("Recetas"), async (page) => page.locator(".dish-card").first().click()]],
  ["recipe-week", "", [nav("Recetas"), async (page) => page.locator(".dish-card").first().click(), click("Ponerla en la semana")]],
  ["cook", "", [click("Cocinar")]],
  ["cook-step", "", [click("Cocinar"), click("Empezar a cocinar")]],
  ["shopping", "", [nav("Compra")]],
  ["nutrition", "", [nav("Nutrición")]],
  ["recipes-hand", "", [nav("Recetas"), click("Con lo que tengo")]],
  ["dishes", "", [nav("Recetas"), click("Mis platos")]],
  ["dish", "", [nav("Recetas"), click("Mis platos"), click(/^Bol de pollo/)]],
  ["dish-propose", "", [nav("Recetas"), click("Mis platos"), click("Proponme un plato"), async (page) => page.locator(".layer button[type=submit]").click()]],
  ["foods", "", [nav("Recetas"), click("Alimentos")]],
  ["food", "", [nav("Recetas"), click("Alimentos"), async (page) => page.locator(".food-page .rows button").nth(1).click()]],
  ["food-new", "", [nav("Recetas"), click("Alimentos"), click("Nuevo alimento")]],
  ["prep", "", [nav("Recetas"), click("Cocinar para varios días")]],
  ["shopping-line", "", [nav("Compra"), async (page) => page.locator('.aisles [aria-label^="Detalle de"]').first().click()]],
  ["shopping-home", "", [nav("Compra"), click("En casa")]],
  ["shopping-costs", "", [nav("Compra"), click("Gasto")]],
  ["week-templates", "", [nav("Semana"), click("Plantillas")]],
  ["log", "", [click("Apuntar algo"), click("Una receta"), async (page) => page.locator(".layer .rows button").first().click()]],
  ["log-adjust", "", [click("No la comí tal cual"), click("Cambiar ingredientes")]],
  ["nutrition-day", "", [nav("Nutrición"), click(/^Ver .* entero$/)]],
  ["nutrition-trends", "", [nav("Nutrición"), click("Evolución")]],
  ["nutrition-report", "", [nav("Nutrición"), click("Informes")]],
  ["settings-tastes", "", [nav("Ajustes"), click("Comida"), click("Gustos"), click("Añadir algo que no comes")]],
  ["settings-food-data", "", [nav("Ajustes"), click("Comida"), click("Datos")]],
  ["nutrition-edit", "", [nav("Nutrición"), click("Cambiar objetivo")]],
  ["settings-food", "", [nav("Ajustes"), click("Comida")]],
  ["today-study", "", [async (page) => page.locator('.day-item:has(.day-word)').first().click()]],
  ["week-study", "", [nav("Semana"), async (page) => page.locator('[data-block^="study-"]').nth(3).click()]],
  ["week-share", "", [nav("Semana"), click("Repartir el estudio")]],
  ["week-subject", "", [nav("Semana"), click("Nueva isla"), async (page) => page.locator(".wk-themes").getByText("Aprender").click(), async (page) => page.getByLabel("Qué vas a estudiar").selectOption({ label: "Historia" })]],
  ["learn-setup", "?learn=off", [nav("Camino")]],
  ["learn-adopt", "?learn=adopt", [nav("Camino")]],
  ["path", "", [nav("Camino")]],
  ["topic", "", [nav("Camino"), click("Ver el tema")]],
  ["session", "", [nav("Camino"), click("Estudiar")]],
  ["practice", "", [nav("Practicar")]],
  ["round", "", [nav("Practicar"), async (page) => page.locator(".formats button").nth(3).click()]],
  ["cards", "", [nav("Biblioteca")]],
  ["card", "", [nav("Biblioteca"), async (page) => page.locator(".card-list button").nth(2).click()]],
  ["card-new", "", [nav("Biblioteca"), click("Nueva tarjeta")]],
  ["films", "", [nav("Biblioteca"), click("Documentales")]],
  ["film", "", [nav("Biblioteca"), click("Documentales"), async (page) => page.locator(".films button").first().click()]],
  ["jot", "", [async (page) => page.keyboard.press("Control+j")]],
  ["inbox", "", [nav("Biblioteca"), click(/^Por ordenar/)]],
  ["sources", "", [nav("Biblioteca"), click("Fuentes")]],
  ["source", "", [nav("Biblioteca"), click("Fuentes"), click(/^SPQR/)]],
  ["map", "", [nav("Biblioteca"), click("Mapa")]],
  ["map-list", "", [nav("Biblioteca"), click("Mapa"), click("Lista"), click("Código de Hammurabi")]],
  ["organize", "", [nav("Biblioteca"), click("Ordenar en temas y colecciones")]],
  ["video", "", [nav("Practicar"), click("Seguir el vídeo")]],
  ["video-recall", "", [nav("Practicar"), click(/^Recordar «The history/)]],
  ["focus-new", "", [nav("Practicar"), click("Sesión a medida")]],
  ["methods", "", [nav("Practicar"), click(/^Todos los métodos/)]],
  ["sessions-past", "", [nav("Practicar"), click(/^Sesiones anteriores/)]],
  ["plans", "", [nav("Practicar"), click(/^Prácticas que se repiten/)]],
  ["works", "", [nav("Practicar"), click(/^Lo que has hecho/)]],
  ["learning", "", [nav("Avance")]],
  ["compare", "", [nav("Avance"), click("Comparar Inglés con antes")]],
  ["goal-learn", "", [nav("Avance"), click(/^Recordar 50 tarjetas/)]],
  ["goal-new", "", [nav("Avance"), click("Añadir una meta")]],
  ["learn-reports", "", [nav("Avance"), click(/^Informes/)]],
  ["learn-report", "", [nav("Avance"), click(/^Informes/), click(/^Diciembre/)]],
  ["milestones", "", [nav("Avance"), click(/^Hitos/)]],
  ["learn-data", "", [nav("Ajustes"), click("Aprender"), click("Datos")]],
  ["settings-learn", "", [nav("Ajustes"), click("Aprender")]],
  ["plan", "", [nav("Plan")]],
  ["exercises", "", [nav("Ejercicios")]],
  ["exercise-new", "", [nav("Ejercicios"), click("Crear ejercicio propio")]],
  ["exercise", "", [nav("Ejercicios"), click("Press de banca con barra Empuje")]],
  ["exercises-flexibility", "", [nav("Ejercicios"), async (page) => page.getByLabel("Para ganar flexibilidad").check(), click("Isquios")]],
  ["exercise-flexibility", "", [nav("Ejercicios"), async (page) => page.getByLabel("Buscar").fill("jefferson"), async (page) => page.locator(".ex-main").first().click(), async (page) => page.locator(".flex-block").scrollIntoViewIfNeeded()]],
  ["guide-flexibility", "", [nav("Plan"), click(/^Ganar flexibilidad/)]],
  ["guide-flexibility-routine", "", [nav("Plan"), click(/^Ganar flexibilidad/), async (page) => page.getByRole("article", { name: "Flexibilidad: fuerza" }).evaluate((e) => e.scrollIntoView())]],
  ["tutorial", "", [nav("Ejercicios"), click("Press de banca con barra Empuje"), click("Ver tutorial")]],
  ["goals", "", [nav("Objetivos")]],
  ["matches", "", [nav("Partidos")]],
  ["matches-empty", "?empty", [nav("Partidos")]],
  ["match-new", "", [nav("Partidos"), click("Añadir partido")]],
  ["match", "", [nav("Partidos"), async (page) => page.locator('.match-list button:has([data-outcome="won"])').click()]],
  ["match-delete", "", [nav("Partidos"), async (page) => page.locator('.match-list button:has([data-outcome="won"])').click(), async (page) => page.locator(".match-actions .btn-danger").click()]],
  ["week-padel", "", [nav("Semana"), async (page) => page.getByRole("button", { name: /^Pádel/ }).first().click()]],
  ["plan-padel", "", [nav("Plan"), async (page) => page.getByLabel("Opciones de Pádel").first().click()]],
  ["today-music", "?music=5&food=off", []],
  ["learn-music", "?music=5", [nav("Camino"), async (page) => page.getByRole("button", { name: /^Producción musical/ }).click()]],
  ["workshop", "?music=5", WORKSHOP],
  ["workshop-video", "?music=5", [...WORKSHOP, click("Empezar")]],
  ["workshop-practice", "?music=5", [...WORKSHOP, click("Empezar"), click("Pasar a la práctica"), async (page) => page.getByRole("checkbox").first().check()]],
  ["workshop-close", "?music=5", [...WORKSHOP, click("Empezar"), click("Pasar a la práctica"), click("He terminado la práctica")]],
  ["workshop-end", "?music=5", [...WORKSHOP, click("Empezar"), click("Pasar a la práctica"), click("He terminado la práctica"), click("Terminar la sesión")]],
  ["prep-workshop", "?sunday&music=5", [click("Preparar la semana"), step(/Estudio/)]],
  ["today-padel", "?padel&food=off&learn=off", []],
  ["goal", "", [nav("Objetivos"), click("Abrir L-sit")]],
  ["goal-form", "", [nav("Objetivos"), click("Crear uno a mi medida")]],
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
  ["week-external", "", [nav("Semana"), async (page) => page.locator('[data-kind="external"]').first().click()]],
  ["calendar", "", [nav("Ajustes"), click("Calendario")]],
  ["calendar-lost", "?noaccess", [nav("Ajustes"), click("Calendario")]],
  ["week-lost", "?noaccess", [nav("Semana")]],
  ["calendar-off", "?empty", [nav("Ajustes"), click("Calendario")]],
  ["settings-copies", "", [nav("Ajustes"), click("Copias")]],
  ["settings-restore", "", [nav("Ajustes"), click("Copias"), click("Elegir una copia")]],
  ["settings-restoring", "", [nav("Ajustes"), click("Copias"), click("Elegir una copia"), async (page) => page.getByLabel(/^Escribe/).fill("RESTAURAR"), click("Restaurar")]],
  ["settings-copy-delete", "", [nav("Ajustes"), click("Copias"), async (page) => page.getByRole("button", { name: /^Borrar la del/ }).first().click()]],
  ["broken", "?broken", []],
  ["onboarding-copy", "?onboarding", [click("Tengo una copia de Plan OS")]],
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
