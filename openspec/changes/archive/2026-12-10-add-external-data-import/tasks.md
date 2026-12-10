# Tasks

## 1. Crate `crates/import`

- [x] 1.1 Tipos (`Record`, `SampleIn`, `ActivityIn`, `Limits`, `ImportError`), conversión de unidades por lista blanca y `natural_key`; test de "Dato original y normalizado" y de claves
- [x] 1.2 Interfaz `FormatAdapter`, detección por contenido y registro; test de "Adapters de formato extensibles"
- [x] 1.3 CSV con mapeo, decimal, desfase y límites; tests de "CSV con mapeo de campos"
- [x] 1.4 JSON v1 y genérico; tests de "JSON propio y genérico"
- [x] 1.5 GPX y TCX con `quick-xml` sin entidades; tests de XXE, bomba y resumen
- [x] 1.6 FIT con `fitparser`, CRC y truncados; tests de "FIT validado"
- [x] 1.7 Fuzz de humo de todos los parsers y límite de memoria; tests de "Robustez" y "Lectura por streaming"

## 2. Almacenamiento y comandos

- [x] 2.1 Migración `0010_imports.sql` (lotes, muestras, agregados, actividades, triggers) y repositorio; tests de actualización desde v9, aislamiento y borrado
- [x] 2.2 Servicio de importación: análisis, duplicados (exactos, conflictos, posibles) y confirmación atómica con hash; tests de "Confirmación atómica" y "Duplicados"
- [x] 2.3 Once comandos con `AppError`, permisos en `build.rs` y capability `main`, bindings ts-rs; tests de comandos, de token `stale` y de capability; revisión de `tauri-security-reviewer`
- [x] 2.4 Comparación importado vs manual y registro de adapters; tests de `imported-vs-manual` e `integration-adapters`, incluido el de arquitectura

## 3. Interfaz (src/features/imports)

- [x] 3.1 Asistente de importación con consentimiento por tipo y mapeo; tests `mockIPC`
- [x] 3.2 Lotes y procedencia, borrado con confirmación y pestaña Comparar; tests `mockIPC`
- [x] 3.3 Textos de privacidad y salud; capturas a 1440 y 900 px

## 4. Verificación

- [x] 4.1 `openspec validate add-external-data-import --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer`; fases 1–9 operativas

> Nota de verificación: `src-tauri` no compila en el contenedor de desarrollo (falta GTK/WebKitGTK), así que 2.3 y 4.1 se comprobaron por lectura (revisor de seguridad y verificador) y quedan pendientes de la compilación en CI y de `npm run tauri dev` en macOS.
