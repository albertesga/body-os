## 1. Datos e imágenes

- [ ] 1.1 Mapa revisado a mano `scripts/exercise-media/mapping.json` (id → fuente, fotogramas, match, nota), revisando cada candidata con hoja de contacto
- [ ] 1.2 Script `scripts/exercise-media/build.py`: alfa, recorte, 480 px, WebP sin pérdida, rellena `media` en `catalog.json`; `data/exercises/media/LICENSE.md`
- [ ] 1.3 `Exercise.media` en `crates/domain` (serde + ts-rs) y validación (roles, licencias, https) con tests, más test de existencia de archivos y tamaño ≤ 3 MB

## 2. Interfaz

- [ ] 2.1 Bloque "Cómo se hace" en `ExerciseSheet` (inicio/final, aviso de variante, atribución) con tests `mockIPC`
- [ ] 2.2 Ajustes → Créditos generado del catálogo, enlace desde la ficha, con tests

## 3. Verificación

- [ ] 3.1 Capturas a 900 y 1440 px con la vista previa y revisión de licencias (fitness-evidence-reviewer no aplica; revisar textos)
- [ ] 3.2 typecheck, lint, tests de frontend y `cargo test`, `openspec validate --strict`, verificador y archivo
