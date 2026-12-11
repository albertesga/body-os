## 1. Datos

- [ ] 1.1 Migración 0012: quitar triggers `*_closed_*` de 0004, añadir `edited_at` y trigger `workout_session_no_reopen`; tests de migración (reabrir rechazado, edición permitida)

## 2. Rust

- [ ] 2.1 Dominio: tipo `WorkoutRecordEdit` y su validación (fecha, duración, nota, series) con tests
- [ ] 2.2 Storage: `update_workout_record` (upsert/borrado de series, quitar ejercicio, renumerar, estado, `edited_at`) con tests
- [ ] 2.3 Storage: `delete_workout_record` (cascada, `exercise_target`, entrada del calendario) con tests
- [ ] 2.4 Tests de datos derivados tras editar y borrar: e1RM/progresión, dashboard, calendario, recomendaciones e informe guardado sin cambios
- [ ] 2.5 Comandos Tauri `update_workout_record` y `delete_workout_record`, permisos en la capability, bindings ts-rs y tests

## 3. Frontend

- [ ] 3.1 Modo edición en el detalle del historial (series, quitar ejercicio, nota, fecha/hora, duración, Guardar/Descartar, errores, "Editado el") con tests `mockIPC`
- [ ] 3.2 Eliminar con diálogo de confirmación y tests `mockIPC`

## 4. Verificación

- [ ] 4.1 `openspec validate --strict`, cargo fmt/clippy/test, lint/typecheck/tests de frontend, capturas 900/1440, `spec-verifier` y `tauri-security-reviewer`
