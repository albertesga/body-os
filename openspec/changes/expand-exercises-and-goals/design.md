## Decisions

1. **Solo adición.** Se conservan ids y versiones previas; sube `version` del catálogo.
2. **Medios** con `scripts/exercise-media/build.py` y su `mapping.json`, revisados a mano en hoja de
   contacto. Límite de imágenes de 3 MB a 4 MB; los clips tienen el suyo en `add-exercise-videos`.
3. **Retos**: campo opcional `art` (id de ejercicio ilustrado) en `skills.json`.
4. **Plan**: los ejercicios de potencia o de alta exigencia (push press, jump squat, dragon flag,
   archer push-up, wall handstand push-up) no entran como propuesta automática.
5. **Rust / IPC / CSP / migraciones**: solo el campo nuevo y sus validaciones.

## Risks / Trade-offs

- Contenido técnico incorrecto → revisión con `fitness-evidence-reviewer` y fuentes de las skills.
