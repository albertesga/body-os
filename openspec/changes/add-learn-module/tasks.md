## 1. Motor

- [ ] 1.1 `crates/learn` con dominio, repositorios, migraciones y contenido de `learn-os@abf2f0d`, y sus 750 pruebas en verde con las versiones de este repo
- [ ] 1.2 `crates/adopt`: la copia segura de `crates/food`, común a los dos módulos, sin cambiar su comportamiento
- [ ] 1.3 Estado de Aprender en `AppState`: abrir `learn.sqlite3`, cerrar una sesión a medias y seguir funcionando si falla, con tests
- [ ] 1.4 Copia de los datos de Learn OS, con tests de original intacto, base dañada, versión más nueva y copia interrumpida
- [ ] 1.5 Tipos del motor exportados con `ts-rs` a `src/ipc/bindings/learn/`

## 2. Comandos

- [ ] 2.1 Alta, perfil, dominios propios y límites de repaso (8 comandos), con tests
- [ ] 2.2 Camino y contenido (4), con tests de no duplicar y de no cambiar lo editado
- [ ] 2.3 Sesión y respuestas (7), con tests de guardado, corrección y cierre inesperado
- [ ] 2.4 Ejercicios sueltos y repasos (4), con tests
- [ ] 2.5 Biblioteca y Avance (7), con tests de búsqueda, versiones y conflicto
- [ ] 2.6 Documentales (3) y vídeos del catálogo en la página puente, con tests de clave desconocida y de vídeos apagados
- [ ] 2.7 Estudio en `get_week`, reparto en huecos y estado de cada sesión (3), con tests

## 3. Interfaz

- [ ] 3.1 Menú con el grupo Aprender, alta, copia de los datos de Learn OS y sección de Ajustes, con tests
- [ ] 3.2 Camino y ficha de tema, con tests
- [ ] 3.3 Sesión guiada: los pasos de los 16 formatos, teclado, voz y cronómetros, con tests
- [ ] 3.4 Practicar: galería y repasos, con tests
- [ ] 3.5 Biblioteca: buscar, ficha, crear, editar y versiones, con tests
- [ ] 3.6 Documentales: catálogo, reproductor y preguntas, con tests
- [ ] 3.7 Avance por dominio, con tests
- [ ] 3.8 Estudio en Semana y en Hoy, con tests
- [ ] 3.9 Datos de ejemplo en `preview/`, créditos y capturas a 900 y 1440 px

## 4. Verificación

- [ ] 4.1 CLAUDE.md, README y CI al día con `crates/learn`
- [ ] 4.2 `openspec validate --strict`, checks de Rust y frontend, `spec-verifier` y `tauri-security-reviewer`
