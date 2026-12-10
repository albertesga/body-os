# Tasks

## 1. Andamiaje

- [x] 1.1 Crear workspace Cargo (`src-tauri`, `crates/domain`, `crates/storage`) con versiones fijadas y verificar `cargo check --workspace`
- [x] 1.2 Crear frontend Vite + TypeScript con lint, typecheck y Vitest y verificar `npm run typecheck` y `npm test` en verde
- [x] 1.3 Configurar Tauri 2 (ventana `main`, capability mínima, CSP, `freezePrototype`, comandos en `AppManifest`) y verificar que el schema generado contiene los permisos usados

## 2. Dominio (crates/domain)

- [x] 2.1 Enums de sexo, experiencia, equipamiento, objetivos y días con ids kebab-case y verificar con tests de serialización
- [x] 2.2 `UserProfileInput::validate()` (rangos, unidades SI, objetivo principal, duraciones, al menos un día y un equipo) y verificar con tests de cada escenario de `user-profile`
- [x] 2.3 Catálogo `data/anatomy/regions.json` con grupos y 27 regiones, textos con fuente verificada o marcada, y verificar con tests de integridad (ids únicos, grupos, vistas, textos)
- [x] 2.4 `validate_selection()` que rechaza ids desconocidos u obsoletos y verificar con tests

## 3. Almacenamiento (crates/storage)

- [x] 3.1 Runner de migraciones con `user_version` y `0001_initial.sql` y verificar con tests de primer arranque, reapertura y versión futura
- [x] 3.2 Repositorio de perfil con guardado transaccional y verificar con tests de guardado, edición, fallo sin datos parciales y reapertura desde archivo
- [x] 3.3 Repositorio de selección muscular y verificar con test de persistencia tras reabrir

## 4. Comandos Tauri

- [x] 4.1 Estado `Db` en `setup` con ruta en el directorio de datos de la app y los 5 comandos con `AppError` serializable, y verificar con tests de comandos (validación, error interno sin detalles)
- [x] 4.2 Exportar tipos TS con `ts-rs` y verificar en CI (`git diff --exit-code src/ipc/bindings` tras `cargo test`) que los tipos generados están al día

## 5. Interfaz

- [x] 5.1 Shell oscura, tokens de diseño y enrutado onboarding / mapa / Settings y verificar con test de `mockIPC` (sin perfil → onboarding; con perfil → mapa)
- [x] 5.2 Wizard de 4 pasos con validación y guardado y verificar con test que lo completa y comprueba la llamada a `save_user_profile` en SI
- [x] 5.3 Settings con edición por secciones y verificar con test de editar peso y de cancelar
- [x] 5.4 Ilustración SVG anterior y posterior con geometría por id y capa profunda y verificar con test de coherencia geometría ↔ catálogo
- [x] 5.5 Interacciones del mapa (hover, tooltip, selección individual/múltiple/modificador, limpiar, zoom, teclado, ARIA) y verificar con tests de interacción
- [x] 5.6 Panel lateral de detalle con huecos vacíos rotulados y verificar con test
- [x] 5.7 Persistencia de la selección con reversión ante error y verificar con test de `mockIPC`
- [x] 5.8 Diseño adaptable y verificar con capturas a 1440 y 900 px de ancho (Playwright contra Vite con IPC simulado)

## 6. Documentación y vocabularios

- [x] 6.1 Ampliar `exercise-library` (`muscles.md` y vocabulario de equipamiento) y README (cómo arrancar la app) y verificar `node scripts/check-env.mjs`

## 7. Verificación

- [x] 7.1 `openspec validate --strict`, `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, lint/typecheck/test de frontend, y revisión con `spec-verifier`, `tauri-security-reviewer` y `fitness-evidence-reviewer` sin hallazgos bloqueantes

## Workflow follow-up

- Archivar el change tras la verificación y el OK del PR.
- Tito prueba `npm run tauri dev` en su Mac.
