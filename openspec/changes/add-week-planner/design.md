## Context

`calendar_entry` guarda fecha civil, tipo, duración y estado, sin hora. Food OS guarda hora por
comida y Learn OS día, hora y minutos. Ninguno de los tres modelos sirve para los otros dos. La
semana necesita una pieza propia que pueda enlazar con ellos sin copiarlos.

## Goals / Non-Goals

**Goals:** una semana que se entiende de un vistazo; una sola fuente de verdad por dato; que Comida,
Aprender y el calendario del Mac puedan conectarse después sin rehacerla.

**Non-Goals:** fusionar bases de datos, red, sincronización, islas que se repiten solas.

## Decisions

1. **La isla es del planificador; el contenido, de su módulo.** `plan_island` guarda fecha local,
   minuto de inicio, duración, tema, título, nota y hecho. Si representa un entreno, apunta a
   `calendar_entry` y toma de ahí título y estado. Alternativa descartada: añadir la hora a
   `calendar_entry`, que obligaría a repetirlo en cada módulo.
2. **Enlace real, no genérico.** Columna `calendar_entry_id` con clave foránea y `UNIQUE`: una sesión
   tiene como mucho una isla. Al borrarse la sesión se borra su isla (`ON DELETE CASCADE`). Cuando
   lleguen Comida y Aprender, cada uno decidirá su enlace en su propio change.
3. **Mover una isla enlazada a otro día usa las reglas de `training-calendar`**: mínimo de dos
   sesiones, máximo diario y entradas con registro. Isla y sesión cambian en una transacción.
   Si se mueve la sesión desde Plan, la isla la sigue a la misma hora.
4. **Quitar una isla enlazada no borra el entreno**: vuelve a "Por colocar".
   Guardar los días fijos rehace las sesiones futuras: la hora pasa a la sesión equivalente (mismo
   día, tipo, rutina y título) en la misma transacción.
5. **Hora local civil** (`date` + `start_min`), como las fechas de `calendar_entry`: las 18:00
   siguen siendo las 18:00 tras un cambio de hora. Las marcas `created_at` y `updated_at`, en UTC.
6. **Solapes permitidos y marcados.** La persona decide; la propuesta nunca los crea.
7. **Propuesta determinista** en `crates/domain/src/week.rs`: función pura que recibe islas, sesiones
   por colocar y el momento actual, y devuelve huecos. No escribe. Se guarda al aceptar, en una
   transacción que vuelve a comprobar los huecos.
8. **Temas como datos.** Cuatro de serie con clave estable (`body`, `food`, `learn`, `family`) y los
   del usuario. Color de una paleta cerrada (los cuatro de los discos y tres más) con contraste
   AA probado en test. Un tema con islas se archiva, no se borra.
9. **Diseño.** Los mismos componentes y tokens de Body OS: Archivo, fondo blanco, bloques planos de
   color con texto grande y separación de 3 px. Sin librería de calendario ni de arrastre: eventos de
   puntero, y teclado y formulario como vías equivalentes.
10. **Menú.** Semana arriba y el grupo "Cuerpo" con los cinco destinos de hoy. Comida y Aprender no
    aparecen en el menú hasta que tengan pantallas.

**En Rust:** validación, enlace, propuesta, copia y resumen de minutos por tema.
**En el frontend:** cuadrícula, arrastre, panel de la isla y deshacer el último borrado (vuelve a crear).

**Comandos nuevos:** `get_week`, `save_island`, `delete_island`, `propose_week`, `apply_week_proposal`,
`copy_week`, `save_theme`, `set_theme_archived`.
`get_calendar` devuelve además `hours`, la hora de cada entrada con isla, para enseñarla en Plan.
**Capabilities:** esos ocho permisos en `main-window`. **CSP y permisos de plugins:** ninguno.

**Migración 0015** (aditiva; se revierte borrando las dos tablas y volviendo a `user_version` 14):

```sql
CREATE TABLE plan_theme (
    id INTEGER PRIMARY KEY,
    key TEXT NULL UNIQUE,            -- body | food | learn | family; NULL si es del usuario
    name TEXT NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 24),
    color TEXT NOT NULL,             -- clave de la paleta, validada en Rust
    weekly_goal_min INTEGER NULL CHECK (weekly_goal_min BETWEEN 15 AND 6000),
    position INTEGER NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
    created_at TEXT NOT NULL, updated_at TEXT NOT NULL
) STRICT;

CREATE TABLE plan_island (
    id INTEGER PRIMARY KEY,
    date TEXT NOT NULL,              -- YYYY-MM-DD local
    start_min INTEGER NOT NULL CHECK (start_min BETWEEN 0 AND 1425),
    duration_min INTEGER NOT NULL CHECK (duration_min BETWEEN 15 AND 720),
    theme_id INTEGER NOT NULL REFERENCES plan_theme (id),
    title TEXT NULL,                 -- NULL si está enlazada: manda la sesión
    note TEXT NULL,
    done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0, 1)),
    calendar_entry_id INTEGER NULL UNIQUE REFERENCES calendar_entry (id) ON DELETE CASCADE,
    created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
    CHECK (start_min + duration_min <= 1440),
    CHECK ((title IS NULL) = (calendar_entry_id IS NOT NULL))
) STRICT;
CREATE INDEX plan_island_date ON plan_island (date);
```

## Risks / Trade-offs

- El PR #29 puede cambiar antes de fusionarse → esta rama parte de él y se actualiza al fusionarse.
- Dos sitios para mover un entreno (Semana y Plan) → una sola función de dominio y tests cruzados.
- Una app anterior no abre la base migrada → aviso en el PR con copia previa de la carpeta de datos.
- Islas de 15 minutos con poco texto → una línea en la cuadrícula; el detalle, en el panel.
