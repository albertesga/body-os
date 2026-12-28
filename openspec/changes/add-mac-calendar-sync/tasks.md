## 1. Prueba real, antes de construir

- [x] 1.1 Prueba mínima en un Mac con cuenta de Google: pedir permiso, leer, crear, mover desde el móvil, borrar y anotar si cambian los identificadores y si el permiso sobrevive a otra compilación

## 2. Dominio y datos

- [x] 2.1 `calendar_sync.rs`: eventos de fuera, qué ocupa, medianoche y cambio de hora, con tests
- [x] 2.2 Reconciliación a tres bandas: crear, cambiar, borrar, traer, conflicto y reenlace, con tests
- [x] 2.3 Freno de seguridad, con tests de calendario ausente y borrado masivo
- [x] 2.4 Migración 0018 y repositorio, con tests desde la 17

## 3. Calendario del Mac

- [x] 3.1 Trait `CalendarStore`, adaptador falso y "no disponible", con tests
- [x] 3.2 Adaptador EventKit: permiso, calendarios, lectura, escritura solo en el propio y aviso de cambios
- [ ] 3.3 `Info.plist`, dependencia solo en macOS y compilación en los tres sistemas

## 4. Comandos

- [x] 4.1 `get_calendar_sync`, `connect_calendar`, `save_calendar_sync` y `disconnect_calendar`, con permisos y tests
- [x] 4.2 `sync_calendar` y `resolve_calendar_pause`: publicar y traer con las reglas de cada módulo, con tests cruzados
- [x] 4.3 `get_week` con eventos de fuera y propuestas que los esquivan (entrenos y estudio), con tests

## 5. Interfaz

- [x] 5.1 Tarjeta "Calendario del Mac" en Fuentes: conectar, elegir, estado, pausa y desconectar, con tests
- [x] 5.2 Eventos de fuera y de todo el día en la Semana, detalle y avisos, con tests y capturas a 900 y 1440 px
- [x] 5.3 Sección propia en Ajustes, acceso desde la Semana y calendario "Plan OS" ya elegido, con tests
- [x] 5.4 Aviso en toda la app cuando macOS retira el permiso, con botón para volver a darlo, con tests

## 6. Verificación

- [ ] 6.1 `openspec validate --strict`, checks de Rust y frontend, `spec-verifier`, `tauri-security-reviewer` y recorrido completo en el Mac
