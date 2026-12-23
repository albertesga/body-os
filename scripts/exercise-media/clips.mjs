// Builds the short local clips of the main lifts (data/exercises/media/<id>/clip.mp4) and writes
// their credit into the catalog. Needs ffmpeg and Playwright.
//
//   node scripts/exercise-media/clips.mjs <folder with the originals>
//
// The originals are "<source> - exercise demonstration video.webm" on Wikimedia Commons, saved as
// <source>.webm (see clips.json). Downloads must be spaced out: Commons answers 429 otherwise.
import { execFileSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const require = createRequire(import.meta.url);
const { chromium } = require(process.env.PLAYWRIGHT_PATH ?? "playwright");
const root = new URL("../../", import.meta.url).pathname;
const originals = process.argv[2];
if (!originals) throw new Error("usage: clips.mjs <folder with the originals>");

const MAX_BYTES = 300 * 1024;
const COLORS = { push: ["#da1f2c", "#fff"], pull: ["#1456c8", "#fff"], legs: ["#f7b500", "#111"], core: ["#0a8445", "#fff"] };
const { credit, clips } = JSON.parse(readFileSync(join(root, "scripts/exercise-media/clips.json"), "utf8"));
const font = readFileSync(join(root, "src/app/fonts/archivo.woff2")).toString("base64");
const catalogPath = join(root, "data/exercises/catalog.json");
const catalog = JSON.parse(readFileSync(catalogPath, "utf8"));
const work = mkdtempSync(join(tmpdir(), "clips-"));
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  for (const c of clips) {
    // The label covers the original one, which is in English.
    const [bg, ink] = COLORS[c.zone];
    await page.setContent(`<style>
      @font-face { font-family: Archivo; src: url(data:font/woff2;base64,${font}); font-weight: 100 900; font-stretch: 62% 125%; }
      body { margin: 0; background: transparent; }
      div { position: absolute; left: 672px; top: 424px; width: 560px; height: 188px; display: grid; place-items: center;
            background: ${bg}; color: ${ink}; font: 800 52px Archivo; font-stretch: 125%; white-space: nowrap; }
    </style><div>${c.label}</div>`);
    await page.evaluate(() => document.fonts.ready);
    const label = join(work, `${c.id}.png`);
    await page.screenshot({ path: label, omitBackground: true });

    const file = `${c.id}/clip.mp4`;
    const out = join(root, "data/exercises/media", file);
    execFileSync("ffmpeg", [
      "-v", "error", "-y", "-ss", String(c.start), "-i", join(originals, `${c.source}.webm`), "-i", label,
      "-filter_complex",
      "[0:v]scale=1280:720:out_color_matrix=bt709:out_range=tv,format=yuv420p[v];[1:v]scale=out_color_matrix=bt709:out_range=tv,format=yuva420p[l];[v][l]overlay,scale=960:540,fps=25,setsar=1[o]",
      "-map", "[o]", "-an", "-c:v", "libx264", "-preset", "veryslow", "-crf", "29", "-profile:v", "high", "-pix_fmt", "yuv420p",
      "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
      "-map_metadata", "-1", "-movflags", "+faststart", out,
    ]);
    const size = statSync(out).size;
    if (size > MAX_BYTES) throw new Error(`${file}: ${size} bytes`);
    const exercise = catalog.exercises.find((e) => e.id === c.id);
    const source_url = `https://commons.wikimedia.org/wiki/File:${c.source}_-_exercise_demonstration_video.webm`;
    exercise.clip = { file, credit: { ...credit, source_url } };
    console.log(file, size);
  }
} finally {
  await browser.close();
  rmSync(work, { recursive: true });
}
writeFileSync(catalogPath, JSON.stringify(catalog, null, 1));
