# Tasks

## 1. Investigación y catálogo

- [x] 1.1 Ampliar la skill `exercise-library` (vocabularios `participation`, `prescription_kind`, `tracking`, prefijo `custom-`, criterio de participación funcional) y `references.md` con las fuentes verificadas (NSCA ETM 4.ª ed., Vigotsky 2018, Kassiano 2022, Lopes 2019), verificado con `node scripts/check-env.mjs`
- [x] 1.2 Escribir `data/exercises/catalog.json` (≈95 fichas, 14 grupos, 7 tipos de equipamiento) y verificarlo con tests de integridad en Rust (ids, vocabularios, referencias cruzadas, un principal mínimo, cobertura de grupos y equipamiento)

## 2. Dominio (crates/domain)

- [x] 2.1 Módulo `exercise`: vocabularios, `Exercise`, carga y validación del catálogo contra el catálogo anatómico, verificado con tests de cada escenario de "Catálogo inicial", "Ficha" y "Participación"
- [x] 2.2 `CustomExerciseInput::validate()` y reglas de selección (músculo principal o secundario, una referencia, `alternative_for` válido), verificado con tests de validación
- [x] 2.3 Cobertura y prescripción orientativa con base por valor, verificado con tests (press de banca, gemelos sin cubrir, isométrico en segundos, objetivo sin tabla)
- [x] 2.4 Búsqueda y filtros en Rust (sin tildes, combinados, "solo mi equipamiento"), verificado con tests de los escenarios de búsqueda

## 3. Almacenamiento (crates/storage)

- [x] 3.1 Migración `0002_exercises.sql` y verificación con tests de primer arranque, actualización desde una base en versión 1 con datos y restricciones (una referencia activa)
- [x] 3.2 Repositorios de ejercicios propios (crear, editar, archivar, restaurar) y favoritos, verificado con tests de persistencia tras reabrir
- [x] 3.3 Repositorio de selección con historial (reemplazo transaccional por músculo, cierre de periodos), verificado con tests de cambio de referencia y quitar/volver a añadir

## 4. Comandos Tauri

- [x] 4.1 Los 7 comandos con `AppError`, permisos en `build.rs` y `capabilities/main.json`, bindings ts-rs, verificado con tests de comandos (validación, catálogo actualizado no toca propios) y revisión de `tauri-security-reviewer`

## 5. Interfaz

- [x] 5.1 Pantalla Biblioteca con búsqueda, filtros, estado vacío y favoritos, verificado con tests `mockIPC`
- [x] 5.2 Ficha de ejercicio (imagen propia, participación con aviso, prescripción con base, variantes, historial vacío), verificado con tests de componentes
- [x] 5.3 Selección por músculo (roles, alternativas, historial) y formulario de ejercicio propio, verificado con tests `mockIPC`
- [x] 5.4 Mapa: panel con ejercicios y cobertura, resaltado de participación y modo cobertura, verificado con tests y capturas a 1440 y 900 px

## 6. Verificación

- [x] 6.1 `openspec validate add-exercise-library --strict`, `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, lint, typecheck y tests de frontend en verde; revisión con `spec-verifier` y `fitness-evidence-reviewer` sin hallazgos bloqueantes
