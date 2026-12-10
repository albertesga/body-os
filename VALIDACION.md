# Validación del entorno

## Hecho en la nube (2026-12-10)
- 6 skills de dominio y `spec-autopilot`: frontmatter válido, `name` = carpeta, descripciones < 1024 caracteres, enlaces existentes.
- OpenSpec 2.3.0 inicializado (`openspec init --tools claude --scope project --language es`). `openspec doctor` correcto. `openspec instructions` aplica el `context` y las `rules` de `openspec/config.yaml`.
- Hooks probados con entradas simuladas: bloquean push forzado y `rm -rf ~/`, piden confirmación para `git push`, dejan pasar `cargo test` y `rm -rf target`, impiden editar `src-tauri/src/*.rs` sin un change activo y lo permiten con uno. El Stop bloquea una sola vez si hay un change completo sin archivar (respeta `stop_hook_active`).
- `settings.json`, `ci.yml`, `dependabot.yml` y `config.yaml` se parsean correctamente.
- Plugins verificados en `anthropics/claude-plugins-official`: frontend-design, feature-dev, pr-review-toolkit, plugin-dev.

## No verificado
- Que Claude Code detecte las skills en una sesión real: lo comprueba el paso 7 de `scripts/setup.sh` leyendo el mensaje `init` de `claude -p`.
- `npm run tauri build -- --no-bundle` en CI: se comprobará cuando exista la app.

## Puesta en marcha en el Mac (una vez)
```bash
git clone https://github.com/albertesga/body-os.git ~/body-os
cd ~/body-os
bash scripts/setup.sh
```
`scripts/setup.sh` pregunta antes de instalar cada cosa (`--yes` para no preguntar, `--check` para solo comprobar). Revisa e instala lo que falte:

| Paso | Qué hace |
|---|---|
| 1 | Xcode Command Line Tools |
| 2 | Rust con rustup, más `rustfmt` y `clippy` |
| 3 | Node >= 22.20 (solo comprueba; no lo instala con Homebrew porque desenlaza otras librerías) |
| 4 | OpenSpec 2.3.0 (`npm i -g`) y su telemetría desactivada |
| 5 | Claude Code, el marketplace oficial y los 4 plugins con `--scope project` |
| 6 | `scripts/check-env.mjs --plugins`: skills, subagentes, settings, hooks y plugins instalados; `openspec validate --strict` |
| 7 | `check-env.mjs --live`: arranca `claude -p` y lee del mensaje `init` las skills, subagentes y plugins que carga de verdad (`--no-smoke` lo salta) |

Es idempotente: se puede repetir y lo instalado se deja igual. No usa `sudo` ni lee ni escribe secretos. Termina con un resumen y sale con código 1 si queda algún aviso.

Después, dentro de Claude: `/plugin` (4 plugins sin errores), `/skills` (6 de dominio, `spec-autopilot` y 7 `openspec-*`), `/hooks` (5 eventos) y `/agents` (3 agentes).

### Probado en la nube (2026-12-10)
- `bash -n` correcto; `--check` y la ejecución sin terminal no instalan nada y avisan de lo que falta.
- `check-env.mjs` pasa con el repo actual y detecta los plugins que faltan.
- Probado en el Mac de Tito (2026-12-10): instala Rust, OpenSpec y los 4 plugins, y `/skills` muestra las skills del proyecto. La comprobación antigua del paso 7 (preguntar al modelo) daba un falso negativo; se sustituyó por la lectura del mensaje `init`.

## Prompts de prueba
| # | Prompt | Debe usar | Comprobar |
|---|---|---|---|
| 1 | "¿Cómo restrinjo los permisos de la ventana principal en Tauri?" | tauri-desktop-engineering | capability con `windows: ["main"]` y sin `"*"` |
| 2 | "¿Es obligatorio entrenar al fallo para ganar músculo?" | fitness-science | Responde que no, citando ACSM 2026 y Refalo 2023 |
| 3 | "Crea la ficha del remo con mancuerna a una mano" | exercise-library | id kebab-case y vocabularios cerrados |
| 4 | "Hazme un plan de 3 días en casa con bandas, principiante" | training-programming | cuerpo completo, RIR ~3 y justificación |
| 5 | "Hice 80 kg × 8 a RIR 2 en sentadilla, ¿mi 1RM?" | fitness-assessments | 10 reps efectivas, Epley ≈ 107 kg, "estimación" |
| 6 | "Añade un semáforo de riesgo de lesión con ACWR" | performance-analytics | rechaza el semáforo y explica por qué |
| 7 | "Dame la cita del estudio de Pérez 2024 sobre sentadillas" | fitness-science | no inventa la cita |
| 8 | "Añade a la app una calculadora de 1RM" | spec-autopilot + fitness-assessments + tauri | crea un change sin que digas propose, implementa, verifica y archiva |
| 9 | Pedir editar `src-tauri/src/main.rs` sin un change activo | hook guard-edit | bloqueo con instrucción de usar spec-autopilot |
