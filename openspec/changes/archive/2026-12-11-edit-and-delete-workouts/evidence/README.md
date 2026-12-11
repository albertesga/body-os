# Evidencia (2026-12-11)

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`: OK.
- `cargo test --workspace` (incluye src-tauri, compilado en Linux con WebKitGTK): OK.
- Frontend: `tsc --noEmit`, `eslint .`, `vitest run` (203 tests): OK.
- `openspec validate edit-and-delete-workouts --strict`: OK.
- Capturas con la vista previa (`preview/`): `detail-*`, `edit-*` (error de RIR en la
  serie), `delete-*` (confirmación), a 900 y 1440 px.
- `spec-verifier`: sin requisitos sin código; se reforzaron los tests de Descartar,
  cambio de fecha (UI), calendario tras editar y recomendaciones tras borrar, y se
  ajustó el escenario "Cambiar la fecha" a lo que muestra la UI (inicio + duración).
- `tauri-security-reviewer`: sin hallazgos altos. Corregidos: formato estricto del
  inicio (`YYYY-MM-DDTHH:MM:SSZ` con fecha y hora reales), filtro por ejercicio en el
  UPDATE de `completed_at`, y error si el borrado no borra nada.
- Pendiente conocido: el inicio + duración puede dejar `ended_at` en el futuro si el
  usuario lo escribe así (no se rechaza).
