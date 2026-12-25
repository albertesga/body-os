## 1. Núcleo

- [x] 1.1 `crates/storage`: instantánea, comprobación del esquema y reemplazo de la base, con tests de ida y vuelta, fichero ajeno, dañado y versión posterior
- [x] 1.2 Copia antes de migrar en las tres bases, con las 3 últimas, y tests de base anterior y de disco sin sitio
- [x] 1.3 `src-tauri`: fichero `.planosbackup` con todo, preparar y comprobar antes de cambiar nada, y volver atrás si falla, con tests de cada escenario
- [x] 1.4 Comandos (estado, guardar, elegir, abrir o borrar una de la app y restaurar), con palabra, permisos y tests

## 2. Interfaz

- [x] 2.1 Ajustes → Copias: guardar, restaurar y la lista de las que guarda la app, con tests
- [x] 2.2 Pantalla de error con «Restaurar una copia» y reinicio, y lo mismo en el primer arranque, con tests

## 3. Cierre

- [ ] 3.1 Datos de ejemplo en `preview/`, capturas a 900 y 1440 px y README
- [ ] 3.2 Verificación: `spec-verifier`, `tauri-security-reviewer`, tests completos y CI
