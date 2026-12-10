# Body OS

App de escritorio de entrenamiento y condición física, local-first, construida con Tauri 2
(Rust + TypeScript). Los datos de salud se quedan en tu equipo.

> Estado: primer módulo (onboarding y mapa corporal) en desarrollo.

## Puesta en marcha

```bash
git clone https://github.com/albertesga/body-os.git ~/body-os
cd ~/body-os
bash scripts/setup.sh
```

El script comprueba e instala, preguntando antes, lo necesario en macOS: Xcode Command Line
Tools, Rust, OpenSpec, Claude Code y sus plugins oficiales. Node >= 22.20 lo comprueba pero no lo
instala. Al final verifica que Claude
detecta las skills, subagentes, hooks y plugins del proyecto. Opciones: `--yes` (sin
preguntas), `--check` (solo comprobar) y `--no-smoke` (no arrancar Claude para verificar).

Luego abre Claude Code en la carpeta con `claude`.

## Arrancar la app en desarrollo

```bash
npm install
npm run tauri dev
```

Los datos se guardan en una base SQLite en la carpeta de datos de la app del sistema
(en macOS, `~/Library/Application Support/app.bodyos.desktop/`). Tests: `cargo test --all`
y `npm test`.

## Cómo se trabaja

- Desarrollo spec-driven automático con [OpenSpec](https://github.com/Fission-AI/OpenSpec):
  pides un cambio y Claude propone la spec, implementa, verifica y archiva sin comandos.
  Solo para a pedir OK en cambios de más de 8 tareas o que tocan datos, migraciones,
  permisos o seguridad.
- Convenciones, arquitectura y reglas: [CLAUDE.md](CLAUDE.md).
- Validación del entorno y prompts de prueba: [VALIDACION.md](VALIDACION.md).

## Estructura

```
.claude/        skills, subagentes, hooks y settings de Claude Code
openspec/       specs vivas (specs/) y cambios en curso (changes/)
scripts/        setup.sh y check-env.mjs
src-tauri/      binario Tauri: comandos, capabilities, configuración
crates/         dominio (Rust puro) y almacenamiento SQLite
src/            interfaz React + TypeScript
data/anatomy/   catálogo anatómico versionado
```

Este repositorio es público: no subas secretos, claves de firma ni datos personales.
