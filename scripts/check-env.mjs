#!/usr/bin/env node
// Static checks of the Body OS Claude Code environment. No dependencies, read-only.
// Usage: node scripts/check-env.mjs [--plugins] [--live]
//   --plugins  also check, with `claude plugin list --json`, that the 4 official
//              plugins are installed and enabled for this project.
//   --live     start Claude Code headless in this folder and read what it really
//              loads (skills, subagents, plugins) from its `system/init` message.
import { readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const PLUGINS = ["frontend-design", "feature-dev", "pr-review-toolkit", "plugin-dev"];
const DOMAIN_SKILLS = ["tauri-desktop-engineering", "fitness-science", "exercise-library",
  "training-programming", "fitness-assessments", "performance-analytics", "spec-autopilot"];
const AGENTS = ["spec-verifier", "tauri-security-reviewer", "fitness-evidence-reviewer"];

let failures = 0;
const ok = (m) => console.log(`  OK    ${m}`);
const fail = (m) => { failures++; console.log(`  FALLO ${m}`); };

function frontmatter(file) {
  const m = readFileSync(file, "utf8").match(/^---\n([\s\S]*?)\n---/);
  if (!m) return null;
  const fm = {};
  for (const line of m[1].split("\n")) {
    const kv = line.match(/^([a-z-]+):\s*(.*)$/);
    if (kv) fm[kv[1]] = kv[2].replace(/^["']|["']$/g, "");
  }
  return fm;
}

console.log("Skills (.claude/skills):");
const skillsDir = join(ROOT, ".claude", "skills");
const found = readdirSync(skillsDir).filter((d) => !d.startsWith("."));
for (const name of found) {
  const file = join(skillsDir, name, "SKILL.md"); // statSync follows the openspec-* symlinks
  if (!existsSync(file) || !statSync(file).isFile()) { fail(`${name}: falta SKILL.md (¿symlink roto?)`); continue; }
  const fm = frontmatter(file);
  if (!fm) fail(`${name}: SKILL.md sin frontmatter`);
  else if (fm.name !== name) fail(`${name}: name del frontmatter es "${fm.name}"`);
  else if (!fm.description || fm.description.length > 1024) fail(`${name}: description vacía o de más de 1024 caracteres`);
  else ok(name);
}
for (const s of DOMAIN_SKILLS) if (!found.includes(s)) fail(`falta la skill ${s}`);
if (!found.some((s) => s.startsWith("openspec"))) fail("no hay skills openspec-*");

console.log("Subagentes (.claude/agents):");
for (const a of AGENTS) {
  const file = join(ROOT, ".claude", "agents", `${a}.md`);
  const fm = existsSync(file) ? frontmatter(file) : null;
  fm?.name === a && fm.description ? ok(a) : fail(`${a}: falta o frontmatter inválido`);
}

console.log("Configuración:");
try {
  const settings = JSON.parse(readFileSync(join(ROOT, ".claude", "settings.json"), "utf8"));
  ok("settings.json es JSON válido");
  for (const p of PLUGINS) {
    settings.enabledPlugins?.[`${p}@claude-plugins-official`] === true ? ok(`${p} habilitado en settings.json`) : fail(`${p} no está en enabledPlugins`);
  }
} catch (e) { fail(`settings.json: ${e.message}`); }
try { execFileSync(process.execPath, ["--check", join(ROOT, ".claude", "hooks", "harness.mjs")]); ok("hooks/harness.mjs compila"); }
catch { fail("hooks/harness.mjs no compila"); }
existsSync(join(ROOT, "openspec", "config.yaml")) ? ok("openspec/config.yaml") : fail("falta openspec/config.yaml");

if (process.argv.includes("--plugins")) {
  console.log("Plugins instalados (claude plugin list):");
  try {
    const list = JSON.parse(execFileSync("claude", ["plugin", "list", "--json"], { cwd: ROOT, encoding: "utf8" }));
    for (const p of PLUGINS) {
      const entry = list.find((e) => e.id === `${p}@claude-plugins-official`);
      if (!entry) fail(`${p}: no instalado`);
      else if (entry.enabled === false) fail(`${p}: instalado pero desactivado`);
      else ok(`${p} (${entry.scope}, v${entry.version})`);
    }
  } catch (e) { fail(`no se pudo ejecutar claude plugin list: ${e.message.split("\n")[0]}`); }
}

if (process.argv.includes("--live")) {
  console.log("Lo que carga Claude Code de verdad (claude -p, mensaje init):");
  let init = null, raw = "";
  try {
    raw = execFileSync("claude", ["-p", "--output-format", "stream-json", "--verbose", "--max-turns", "1", "Responde solo: ok"],
      { cwd: ROOT, encoding: "utf8", timeout: 180_000, stdio: ["ignore", "pipe", "pipe"] });
  } catch (e) { raw = `${e.stdout || ""}`; } // auth errors still print the init message first
  for (const line of raw.split("\n")) {
    try { const d = JSON.parse(line); if (d.type === "system" && d.subtype === "init") { init = d; break; } } catch {}
  }
  if (!init) fail("claude -p no devolvió el mensaje init; ejecuta `claude` en esta carpeta para ver el error");
  else {
    const skills = (init.skills || []).map(String);
    const missingSkills = [...DOMAIN_SKILLS, "openspec-propose"].filter((s) => !skills.includes(s));
    missingSkills.length ? fail(`skills no cargadas: ${missingSkills.join(", ")}`) : ok(`${skills.length} skills cargadas, incluidas las ${DOMAIN_SKILLS.length} del proyecto y openspec-*`);
    const agents = (init.agents || []).map(String);
    const missingAgents = AGENTS.filter((a) => !agents.includes(a));
    missingAgents.length ? fail(`subagentes no cargados: ${missingAgents.join(", ")}`) : ok("3 subagentes del proyecto cargados");
    const plugins = (init.plugins || []).flatMap((p) => [p.name, String(p.source || "").split("@")[0]]);
    const missingPlugins = PLUGINS.filter((p) => !plugins.includes(p));
    missingPlugins.length ? fail(`plugins no cargados: ${missingPlugins.join(", ")}`) : ok("4 plugins oficiales cargados");
  }
}

console.log(failures ? `\n${failures} fallo(s).` : "\nTodo correcto.");
process.exit(failures ? 1 : 0);
