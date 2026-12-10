# Tasks

## 1. Dominio (crates/domain/src/goals)

- [x] 1.1 `data/goals/skills.json` (26 habilidades, etapas, `source`, `demanding`) y plantillas de rendimiento, con carga validada; tests de "Catálogo de habilidades por categoría", "Etapas con criterio opcional" y "Fuente de cada progresión" — `catalog.rs` tests (incluye avanzada ⇒ exigente)
- [x] 1.2 Tipos y validación de objetivo, etapas e hitos (título, unidad, rango, fecha ≤5 años, límites de progresión propia, etapa lograda no se quita); tests de "Datos de un objetivo" y "Progresiones personalizadas" — `goal.rs` tests
- [x] 1.3 Progreso, nivel, próximo hito, hitos alcanzados, criterio de etapa y propuesta de completar; tests de "Tipos y origen de los valores", "Hitos", "Progreso hacia el objetivo" y "Registrar progresión" — `progress.rs` tests
- [x] 1.4 Medios puros: detección por firma, límites de tamaño, nombre generado y parser de `Range`; tests de "Adjuntar foto o vídeo" y "Visualización solo por id" — `media.rs` tests

## 2. Almacenamiento

- [x] 2.1 Migración `0007_goals.sql` (seis tablas, CHECKs, trigger de `goal_event`) con test de actualización desde la versión 6 con datos — `migrations.rs::upgrade_from_version_6_keeps_targets_and_adds_goals`
- [x] 2.2 Repositorio de objetivos, etapas, hitos, intentos, medios e historial en transacciones (crear objetivo de rendimiento reutilizando el `metric_target` activo); tests de storage de "Estados y retos completados", "Historial del objetivo", "Borrar un intento" y "Objetivo por métrica compartido con Objetivos" — `crates/storage/src/goals.rs` tests (límite de 5 dentro de la transacción)

## 3. Núcleo Tauri (src-tauri)

- [x] 3.1 13 comandos con `AppError`, permisos en `build.rs`, capability `main` y bindings ts-rs; tests de comandos de "Registrar un intento", "Intentos en objetivos de rendimiento" y estados — `src-tauri/src/goals.rs` tests (orden, desmarcar, target desde Objetivos)
- [x] 3.2 `tauri-plugin-dialog` solo desde Rust, copia en streaming con `.part` y protocolo `bodyos-media` por id con rangos; CSP `img-src`/`media-src`; tests del manejador del protocolo (404, 206, 416) y de copia fallida sin restos — tests `media_import_serve_and_delete`, `large_media_is_served_in_bounded_chunks_and_orphans_are_cleaned`; selector con ventana padre y un import a la vez; protocolo solo para `main`, ≤8 peticiones concurrentes

## 4. Interfaz (src/features/goals)

- [x] 4.1 Pantalla Objetivos: lista por categoría y prioridad, "Retos completados", abandonados, sin gamificación; tests `mockIPC` de "Lista y vista de progresión" — `GoalsScreen.test.tsx`
- [x] 4.2 Asistente de nuevo objetivo (habilidad, plantilla de rendimiento con lado o variante, libre, habilidad propia) y edición de progresión; tests `mockIPC` — `GoalsScreen.test.tsx`
- [x] 4.3 Detalle: escalera de etapas, hitos, gráfico, historial, aviso de seguridad, rótulo de fuente y target compartido; tests `mockIPC` — `GoalsScreen.test.tsx`
- [x] 4.4 Formulario de intento con cronómetro, práctica en rendimiento, enlace a "Registrar resultado", adjuntar/ver/quitar medios con aviso de metadatos; tests `mockIPC` de "Cronómetro de duración" y "Borrar medios"; capturas a 1440 y 900 px — `GoalsScreen.test.tsx`; capturas con datos simulados en project-files `evidence/`

## 5. Verificación

- [x] 5.1 `openspec validate add-goals-and-skill-progressions --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer` sin hallazgos bloqueantes — todo en verde (cargo test 595, vitest 154); hallazgos de los revisores corregidos (ningún alto de seguridad)
