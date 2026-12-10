---
name: tauri-desktop-engineering
description: Ingeniería de la app de escritorio Body OS con Tauri 2 (Rust + WebView). Úsala al crear o revisar comandos Rust (#[tauri::command]), IPC invoke/eventos/canales, capabilities y permisos, CSP, estado gestionado, persistencia SQLite local, plugins oficiales de Tauri, empaquetado, firma, updater o tests con mocks de IPC. Triggers - "tauri", "src-tauri", "tauri.conf.json", "capability", "permission", "invoke", "comando Rust", "IPC", "CSP", "bundle", "updater", "WebView", "migración SQLite", "cargo tauri".
---

# Tauri 2 desktop engineering (Body OS)

Guía para escribir código Tauri 2 seguro y mantenible. No decide producto ni ciencia del
ejercicio: eso es de las skills de dominio. Versión de referencia verificada el 2026-12-10:
crate `tauri` 2.13.0 (28-nov-2026). Ver [references.md](references.md).

## Antes de escribir código

1. Lee `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json` y `src-tauri/capabilities/`
   para conocer la versión real y los permisos actuales. No asumas versiones.
2. Si una API no aparece en la versión instalada, consulta la doc oficial (v2.tauri.app o
   docs.rs del crate) antes de usarla. Nunca uses APIs de Tauri 1 (`allowlist`,
   `tauri::api::*`, `@tauri-apps/api/tauri`): en v2 son capabilities/permissions y
   `@tauri-apps/api/core`.
3. Comprueba si el cambio afecta a la frontera de confianza (WebView → Rust). Si sí,
   aplica la sección de seguridad entera.

## Arquitectura por defecto

- **Rust es el núcleo**: dominio, cálculos (1RM, volumen, cargas), validación y acceso a
  datos viven en Rust, en crates/módulos sin dependencia de Tauri para poder testearlos
  con `cargo test` sin WebView.
- **La WebView es UI**: no contiene reglas de negocio ni SQL. Llama a comandos tipados.
- **Persistencia local-first**: SQLite gestionado desde Rust (p. ej. `rusqlite` o `sqlx`)
  con migraciones versionadas. Preferirlo a `tauri-plugin-sql` desde el frontend, porque
  ese plugin expone SQL arbitrario a la WebView y amplía la superficie de ataque.
- **Comandos finos**: un comando = un caso de uso (`log_set`, `get_session`), con
  argumentos y respuesta `serde` tipados y errores propios serializables.

```rust
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("validación: {0}")] Validation(String),
    #[error("base de datos")] Db(#[from] rusqlite::Error),
}
impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string()) // no filtrar detalles internos
    }
}

#[tauri::command]
async fn log_set(state: tauri::State<'_, Db>, input: NewSet) -> Result<SetId, AppError> {
    input.validate()?;               // valida SIEMPRE en Rust, aunque la UI ya valide
    state.insert_set(&input).await.map_err(Into::into)
}
```

## Estado

- Registra con `app.manage(...)` en `setup` y recibe `State<'_, T>` en comandos.
- `std::sync::Mutex` basta salvo que mantengas el guard a través de `.await`
  (entonces `tokio::sync::Mutex`). No envuelvas en `Arc`: Tauri ya lo gestiona.
- El tipo de `State<T>` debe coincidir exactamente con el registrado; si no, falla en
  runtime (no en compilación). Usa alias de tipo.

## Seguridad (obligatorio)

1. **Capabilities por ventana**: un archivo por capability en `src-tauri/capabilities/`,
   con `windows` explícitas (nunca `"*"`), `platforms` cuando aplique y `$schema`
   apuntando a `../gen/schemas/desktop-schema.json`.
2. **Mínimo privilegio**: solo los permisos que usa la ventana. Nada de `*:default` por
   comodidad sin revisar qué incluye. Scopes de `fs` limitados a `$APPDATA/...`.
3. **Comandos propios**: restringe qué comandos se exponen (`AppManifest::commands` en
   `build.rs`) y valida cada argumento. Un scope vacío no es denegación por defecto.
4. **CSP** estricta en `tauri.conf.json` (`default-src 'self'`; sin `unsafe-eval`; sin
   orígenes remotos salvo necesidad documentada). Activa `freezePrototype: true`.
5. **Asset protocol**: desactivado o con scope concreto; nunca `/**/*`.
6. **Navegación**: sin contenido remoto. Desde 2.12 hay opción para limitar la navegación
   a dominios de la app; si no se usa, bloquea navegación externa con un handler.
7. **Secretos**: nunca en el bundle ni en el frontend.
8. **Dependencias**: fija versiones, revisa avisos (`cargo audit`, `npm audit`) y los
   GHSA de Tauri al actualizar.

Plantilla mínima de capability:

```json
{
  "$schema": "../gen/schemas/desktop-schema.json",
  "identifier": "main-window",
  "description": "Permisos de la ventana principal",
  "windows": ["main"],
  "platforms": ["linux", "macOS", "windows"],
  "permissions": ["core:default"]
}
```

## IPC

- `invoke` para petición/respuesta; **eventos** para notificaciones pequeñas;
  **channels** (`tauri::ipc::Channel`) para flujos ordenados o grandes (p. ej. import de
  históricos). No envíes blobs grandes como JSON en eventos.
- Los nombres de comando y payloads son contrato: cambia ambos lados en el mismo commit y
  genera/actualiza los tipos TS (p. ej. `specta`/`ts-rs` si el proyecto lo adopta).

## Tests

- Dominio: `cargo test` en crates puros.
- Comandos: `tauri::test` (mock runtime) para lógica de comandos.
- Frontend: `mockIPC` de `@tauri-apps/api/mocks` para simular `invoke`; limpia con
  `clearMocks()` en `afterEach`.
- E2E: WebDriver (`tauri-driver`) cuando haga falta; no disponible en macOS.

## Reglas anti-alucinación

- No inventes nombres de permisos: compruébalos en `src-tauri/gen/schemas/*.json` o en la
  página del plugin. Si no existe el schema, ejecuta el build o di que no lo has verificado.
- No inventes plugins ni versiones. Antes de añadir uno, confirma que existe en
  github.com/tauri-apps/plugins-workspace o en crates.io/npm con la misma versión mayor.
- Si una recomendación de esta skill contradice la doc oficial vigente, gana la doc:
  dilo y propón actualizar esta skill.
- No ejecutes `cargo tauri build`, firmas ni publicaciones sin que te lo pidan.

## Ejemplos de uso

- "Añade un comando para guardar una serie" → struct `NewSet` con validación, comando
  async, test de dominio, binding TS y, si hace falta, permiso en la capability de `main`.
- "Revisa la seguridad de tauri.conf.json" → checklist de la sección de seguridad, con
  cada hallazgo citando el archivo y la línea.
- "Importar 5 años de historial CSV" → parseo en Rust, progreso por `Channel`,
  transacción SQLite por lotes.
