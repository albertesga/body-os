## 1. Dominio y datos

- [x] 1.1 `crates/domain/src/week.rs`: isla, tema, paleta, validaciones y minutos por tema, con tests
- [x] 1.2 Propuesta de semana determinista, con tests de huecos, pasado, día propio y sin sitio
- [x] 1.3 Migración 0015 y repositorio `week.rs`, con tests de migración desde la 14, enlace único y borrado en cascada

## 2. Comandos

- [x] 2.1 `get_week`, `save_island` y `delete_island`, con permisos y tests
- [x] 2.2 Mover una isla enlazada y su sesión en una transacción, desde Semana y desde Plan, con tests cruzados
- [x] 2.3 `propose_week`, `apply_week_proposal` y `copy_week`, con tests
- [x] 2.4 `save_theme` y `set_theme_archived`, con tests

## 3. Interfaz

- [x] 3.1 Menú con Semana y el grupo Cuerpo, atajos y marca, con tests
- [x] 3.2 Cuadrícula de la semana: islas, solapes, hora actual, arrastrar, alargar y teclado, con tests
- [x] 3.3 Panel de la isla, "Por colocar", temas y tiempo por tema, con tests
- [x] 3.4 Propuesta con vista previa y copia a la próxima semana, con tests
- [x] 3.5 Hora de la sesión en Plan y datos de ejemplo en `preview/`, con capturas a 900 y 1440 px

## 4. Verificación

- [ ] 4.1 `openspec validate --strict`, checks de Rust y frontend, `spec-verifier` y `tauri-security-reviewer`
