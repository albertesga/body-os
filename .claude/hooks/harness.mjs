#!/usr/bin/env node
// Body OS harness hooks for Claude Code. Node >= 18, no dependencies.
// Usage (from .claude/settings.json): node harness.mjs <session-start|prompt|guard-bash|guard-edit|post-edit|stop>
import { readFileSync, readdirSync, existsSync, statSync } from "node:fs";
import { join, relative, extname, sep } from "node:path";
import { execFileSync } from "node:child_process";

const ROOT = process.env.CLAUDE_PROJECT_DIR || process.cwd();
const CHANGES = join(ROOT, "openspec", "changes");
const mode = process.argv[2];

function readStdin() {
  try { return JSON.parse(readFileSync(0, "utf8") || "{}"); } catch { return {}; }
}
function out(obj) { process.stdout.write(JSON.stringify(obj)); }
function has(cmd) {
  try { execFileSync("sh", ["-c", `command -v ${cmd}`], { stdio: "ignore" }); return true; } catch { return false; }
}

function activeChanges() {
  if (!existsSync(CHANGES)) return [];
  return readdirSync(CHANGES)
    .filter((n) => n !== "archive" && !n.startsWith(".") && statSync(join(CHANGES, n)).isDirectory())
    .map((name) => {
      const tasks = join(CHANGES, name, "tasks.md");
      let done = 0, total = 0;
      if (existsSync(tasks)) {
        for (const line of readFileSync(tasks, "utf8").split("\n")) {
          if (/^\s*- \[[ xX]\]/.test(line)) { total++; if (/^\s*- \[[xX]\]/.test(line)) done++; }
        }
      }
      return { name, done, total };
    });
}
function summary(changes) {
  if (!changes.length) return "No hay changes de OpenSpec activos.";
  return "Changes activos: " + changes.map((c) => `${c.name} (${c.done}/${c.total} tareas)`).join(", ");
}

// Code that must be covered by an OpenSpec change before it is edited.
const CODE_DIRS = ["src", join("src-tauri", "src"), "crates"];
const CODE_EXT = new Set([".rs", ".ts", ".tsx", ".js", ".jsx", ".svelte", ".vue", ".css", ".sql"]);
function isAppCode(file) {
  const rel = relative(ROOT, file);
  if (rel.startsWith("..")) return false;
  return CODE_EXT.has(extname(rel)) && CODE_DIRS.some((d) => rel === d || rel.startsWith(d + sep));
}
const SECURITY_FILES = [/src-tauri[\\/]capabilities[\\/]/, /tauri\.conf\.json$/, /src-tauri[\\/]build\.rs$/, /Cargo\.toml$/, /package\.json$/];

switch (mode) {
  case "session-start": {
    const tools = ["openspec", "cargo", "node", "npm"].map((t) => `${t}:${has(t) ? "sí" : "no"}`).join(" ");
    out({ hookSpecificOutput: { hookEventName: "SessionStart", additionalContext:
      `Body OS. ${summary(activeChanges())} Herramientas: ${tools}. ` +
      "Para cualquier cambio de comportamiento usa la skill spec-autopilot (OpenSpec automático)." } });
    break;
  }
  case "prompt": {
    readStdin();
    out({ hookSpecificOutput: { hookEventName: "UserPromptSubmit", additionalContext:
      `${summary(activeChanges())} Si la petición cambia comportamiento de la app, aplica spec-autopilot ` +
      "sin esperar a que el usuario diga propose/apply. Para a pedir OK solo si el change tiene más de 8 tareas " +
      "o toca datos, migraciones, permisos o seguridad. Si es pregunta o cambio trivial, no." } });
    break;
  }
  case "guard-bash": {
    const cmd = String(readStdin()?.tool_input?.command || "");
    const deny = [
      [/git\s+push\b.*(--force\b|-f\b|--force-with-lease)/, "push forzado"],
      [/git\s+reset\s+--hard/, "git reset --hard"],
      [/\brm\s+-[a-z]*r[a-z]*f?[a-z]*\s+(\/|~|\$HOME|\.\.)(\s|$|\/)/, "borrado recursivo fuera del proyecto"],
      [/\b(npm|cargo|pnpm|yarn)\s+publish\b/, "publicación de paquetes"],
      [/curl[^|]*\|\s*(sudo\s+)?(sh|bash|zsh)\b/, "ejecutar scripts remotos"],
    ];
    for (const [re, why] of deny) {
      if (re.test(cmd)) {
        out({ hookSpecificOutput: { hookEventName: "PreToolUse", permissionDecision: "deny",
          permissionDecisionReason: `Bloqueado por el harness de Body OS: ${why}. Pide permiso explícito a Tito.` } });
        process.exit(0);
      }
    }
    if (/\bgit\s+push\b/.test(cmd) || /tauri\s+build\b.*--(bundles|release)|tauri\s+signer/.test(cmd)) {
      out({ hookSpecificOutput: { hookEventName: "PreToolUse", permissionDecision: "ask",
        permissionDecisionReason: "Push, build de release o firma: requiere confirmación (CLAUDE.md regla 7)." } });
    }
    break;
  }
  case "guard-edit": {
    if (process.env.BODYOS_SPEC_GUARD === "off") break;
    const file = readStdin()?.tool_input?.file_path;
    if (file && isAppCode(file) && activeChanges().length === 0) {
      out({ hookSpecificOutput: { hookEventName: "PreToolUse", permissionDecision: "deny",
        permissionDecisionReason:
          "Body OS exige un change de OpenSpec activo antes de editar código de la app. " +
          "Aplica la skill spec-autopilot: crea el change (proposal, specs, design, tasks), valídalo y vuelve a intentarlo." } });
    }
    break;
  }
  case "post-edit": {
    const file = readStdin()?.tool_input?.file_path;
    if (!file || !existsSync(file)) break;
    const notes = [];
    try {
      if (file.endsWith(".rs") && has("rustfmt")) execFileSync("rustfmt", ["--edition", "2021", file], { stdio: "ignore" });
      const prettier = join(ROOT, "node_modules", ".bin", "prettier");
      if (/\.(ts|tsx|js|jsx|svelte|vue|css|json)$/.test(file) && existsSync(prettier)) {
        execFileSync(prettier, ["--write", file], { stdio: "ignore" });
      }
    } catch { notes.push(`El formateo de ${relative(ROOT, file)} falló; revísalo.`); }
    if (SECURITY_FILES.some((re) => re.test(file))) {
      notes.push(`Has editado ${relative(ROOT, file)}, que afecta a seguridad o dependencias: ` +
        "antes de terminar, pasa el subagente tauri-security-reviewer.");
    }
    if (notes.length) out({ hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext: notes.join(" ") } });
    break;
  }
  case "stop": {
    const input = readStdin();
    if (input.stop_hook_active) break;
    const finished = activeChanges().filter((c) => c.total > 0 && c.done === c.total);
    if (finished.length) {
      out({ decision: "block", reason:
        `Los changes ${finished.map((c) => c.name).join(", ")} tienen todas las tareas hechas pero no están archivados. ` +
        "Sigue la fase 5 de spec-autopilot (verificar y archivar) o explica al usuario por qué no se archivan." });
      break;
    }
    if (has("openspec") && existsSync(CHANGES)) {
      try {
        execFileSync("openspec", ["validate", "--all", "--strict", "--no-interactive"],
          { cwd: ROOT, stdio: "pipe", env: { ...process.env, OPENSPEC_TELEMETRY: "0" } });
      } catch (e) {
        const msg = String(e.stdout || e.stderr || "").slice(0, 1500);
        out({ decision: "block", reason: `openspec validate --all --strict falla:\n${msg}\nCorrígelo antes de terminar.` });
      }
    }
    break;
  }
  default:
    process.stderr.write(`harness.mjs: modo desconocido "${mode}"\n`);
}
process.exit(0);
