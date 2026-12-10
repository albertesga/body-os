# Proposal

## Why

Body OS aún no tiene código de aplicación. La primera funcionalidad debe capturar el perfil
del usuario (datos, equipamiento, objetivos y disponibilidad) y ofrecer un mapa anatómico
interactivo que será el centro visual de la app: sobre él se colgarán después ejercicios y
métricas. Hace falta además el andamiaje Tauri 2 mínimo y seguro para alojarlo.

## What Changes

- Andamiaje inicial: workspace Cargo (`src-tauri`, `crates/domain`, `crates/storage`),
  frontend TypeScript + Vite en `src/`, base de datos SQLite local con migraciones
  versionadas y configuración de seguridad Tauri de mínimo privilegio.
- Onboarding en cuatro pasos (perfil, equipamiento, objetivos, disponibilidad) que se
  guarda en SQLite y se puede editar después desde Settings.
- Catálogo anatómico versionado (`data/anatomy/`) con grupos y regiones musculares de ids
  estables, independiente de la ilustración y de ejercicios o mediciones.
- Mapa corporal SVG interactivo (vista anterior y posterior, hover, tooltip, selección
  individual y múltiple, zoom, teclado) con panel lateral de detalle. La selección persiste.
- Nuevos comandos IPC tipados para perfil, catálogo anatómico y selección muscular.

**Afecta a**: esquema SQLite (migración inicial), datos de salud (edad, sexo, altura, peso,
cintura) guardados solo en local, y seguridad Tauri (capabilities, CSP, comandos expuestos).

## Capabilities

### New Capabilities
- `app-foundation`: base de la app de escritorio: almacenamiento local SQLite con
  migraciones, frontera IPC tipada y configuración de seguridad.
- `user-profile`: onboarding y edición del perfil, equipamiento, objetivos y disponibilidad.
- `body-map`: catálogo anatómico, mapa corporal interactivo y selección muscular persistente.

### Modified Capabilities
- Ninguna (no hay specs previas).

## Impact

- Código nuevo en `src-tauri/`, `crates/domain`, `crates/storage`, `src/`, `data/anatomy/`.
- Dependencias nuevas (ver design.md): Tauri 2.x, SQLite embebido, framework UI y
  utilidades de test. Ninguna con red.
- CI: se activan los jobs de Rust y frontend existentes al aparecer `Cargo.toml` y
  `package-lock.json`.
- Skill `exercise-library`: se amplía el vocabulario de músculos (`muscles.md`) y de
  equipamiento con los ids nuevos que pide el onboarding.

## Fuera de alcance

- Ejercicios asociados a músculos, métricas, planes, tests y cribado (solo se reservan los
  huecos en el panel lateral).
- Lateralidad (izquierdo/derecho): una región se selecciona en ambos lados a la vez.
- Varios usuarios, sincronización, backup en la nube, importación/exportación.
- Conversión de unidades imperiales (la UI muestra cm y kg en esta versión).
- Builds de release, firma y empaquetado.

## Suposiciones (sin preguntar)

- Un único usuario local: sin `user_id` en las tablas.
- Edad: se guarda la edad declarada junto a la fecha en que se declaró, para poder
  derivarla más adelante sin pedir la fecha de nacimiento.
- "Disponibilidad semanal" del paso de perfil y el paso "Disponibilidad" se unifican en un
  solo paso: días disponibles (lunes a domingo), duración preferida y duración máxima.
- Niveles de experiencia: `none`, `beginner` (<6 meses), `intermediate` (6 meses a 3 años),
  `advanced` (>3 años). El corte de 6 meses viene de `training-programming`; el de 3 años
  es convención práctica **sin referencia verificada**.
- "Gimnasio completo" se guarda como un equipo más; la expansión a equipos concretos queda
  para el módulo de programación.
- Músculos profundos (transverso abdominal, y romboides bajo el trapecio) se muestran en
  una capa "profunda" conmutable en lugar de dibujarse encima de los superficiales.
- La ilustración es esquemática y propia (sin assets de terceros); sigue la anatomía real
  de forma simplificada y no sirve como referencia médica.
- Textos de función y ubicación de cada músculo redactados en español a partir de fuentes
  verificadas online (OpenStax Anatomy and Physiology 2e y StatPearls), citadas en el
  catálogo. No se copia texto de las fuentes (OpenStax es CC BY-NC-SA).
