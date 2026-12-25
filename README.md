# Body OS

App de escritorio para organizar la semana: entrenamiento, comidas, estudio y tu propio tiempo. Local-first,
construida con Tauri 2 (Rust + TypeScript). Los datos de salud se quedan en tu equipo. En la interfaz
se llama Plan OS.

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

Los datos se guardan en tres bases SQLite, una de entrenamiento, otra de comidas y otra de estudio, en la carpeta de
datos de la app del sistema (en macOS, `~/Library/Application Support/app.bodyos.desktop/`). Tests: `cargo test --all`
y `npm test`.

En **Ajustes, Copias** se guarda todo Plan OS en un solo fichero `.planosbackup` (sin cifrar) y se vuelve a él, también en
un ordenador nuevo o si la app no puede abrir sus datos. Antes de restaurar, y antes de que una versión nueva cambie las
bases, la app guarda sola una copia en `backups/`, en esa misma carpeta. Comida y Aprender tienen además su copia suelta; la
previa a restaurarla o a borrar sus datos va a `food-backups/` o `learn-backups/`.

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
crates/         dominio (Rust puro), almacenamiento SQLite y motores de comidas y de estudio
src/            interfaz React + TypeScript
data/           catálogos versionados (anatomía, ejercicios) y vídeos de recetas
```

Este repositorio es público: no subas secretos, claves de firma ni datos personales.
