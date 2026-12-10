# Referencias técnicas (consultadas el 2026-12-10)

Fuente primaria: documentación oficial de Tauri 2. Comprueba de nuevo antes de decisiones de versión.

- Versiones del crate `tauri` (2.13.0 del 28-nov-2026 era la última listada): https://v2.tauri.app/release/tauri/
- Notas de 2.12.0 (navegación limitada a dominios de la app, fix GHSA-w28w-mhc8-qvjv sobre payloads de channels, fin de Windows 7): https://v2.tauri.app/release/tauri/v2.12.0/
- Modelo de seguridad y subpáginas (permisos, scopes, capabilities, CSP, asset protocol, runtime authority): https://v2.tauri.app/security
- Capabilities (archivos en `src-tauri/capabilities`, `windows`, `platforms`, `remote`, `$schema`): https://v2.tauri.app/security/capabilities/
- Gestión de estado (`manage`, `State<T>`, Mutex std vs tokio, sin `Arc`): https://v2.tauri.app/develop/state-management/
- Mocks de IPC para tests (`mockIPC`, `clearMocks`): https://v2.tauri.app/develop/tests/mocking/
- WebDriver: https://v2.tauri.app/develop/tests/webdriver/
- Plugin SQL (sqlx; SQLite/MySQL/Postgres): https://v2.tauri.app/plugin/sql/
- Errores de configuración frecuentes (asset scope comodín, scopes vacíos, `freezePrototype`, ventanas `"*"`, navegación libre). Fuente secundaria (Snyk): https://snyk.io/articles/5-common-security-misconfigurations
