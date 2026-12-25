## Context

Hay tres bases SQLite separadas y una carpeta con las fotos y vídeos de los intentos. `crates/food` y `crates/learn` ya saben
crear, comprobar y restaurar su copia. `crates/storage` no.

## Goals / Non-Goals

- Un fichero con todo, fácil de guardar y de recuperar.
- Que ninguna actualización pueda dejar sin datos.
- Fuera: cifrado, nube, copias programadas y mezclar una copia con lo que hay.

## Decisions

- **Fichero `.planosbackup`**: un ZIP con `manifest.json` (formato, versión, fecha, y SHA-256 y tamaño de cada parte),
  `body.sqlite`, la copia de Comida y la de Aprender tal como las crean sus motores, y `media/`. Reutilizar las copias de cada
  motor evita una segunda forma de comprobarlas.
- **`crates/storage` aprende a copiar**: instantánea con `VACUUM INTO`, y al restaurar comprueba en un fichero aparte la
  integridad, las claves ajenas, la versión y que el esquema sea exactamente el de esa versión, sin tablas, vistas ni
  disparadores ajenos. Después aplica las migraciones que falten. Las partes de Comida y de Aprender pasan por la comprobación
  de sus motores, la misma de sus copias sueltas: todo su esquema y ninguna vista ni disparador ajeno.
- **Restaurar en dos pasos**: primero se preparan y comprueban todas las partes; solo si todas valen se guarda la copia
  previa y se reemplazan. Si una falla al reemplazar, se vuelve a la copia previa.
- **Antes de migrar**: al arrancar, `src-tauri` mira la versión de las tres bases sin escribir en ellas. Si alguna es anterior,
  guarda un solo `.planosbackup` con las tres (sin fotos ni vídeos, que no cambian) y después las abre, que es lo que las
  migra. Una copia por actualización y no una por base: así se vuelve a un momento de todo Plan OS. Si no se puede guardar
  (disco lleno), no migra y lo dice: los datos quedan como estaban y la versión anterior los sigue abriendo.
- **Desde la pantalla de error**: la base que no se abre se aparta con otro nombre, nunca se borra, y la app se reinicia
  con la copia.
- **En el primer arranque**: la configuración inicial enlaza «Tengo una copia de Plan OS», para estrenar ordenador sin
  contestar antes a unas preguntas que la copia ya responde.
- **Nombres dentro del ZIP**: solo se leen los que escribe la app; los de `media/` tienen que ser los nombres aleatorios que
  ella crea. Ningún nombre del fichero decide una ruta.
- **Una palabra**: RESTAURAR, comprobada otra vez en Rust, como en Comida y Aprender.

## Risks / Trade-offs

- Con vídeos el fichero puede ocupar varios GB → se dice cuánto ocupan y se pueden dejar fuera.
- Las copias previas ocupan sitio → se quedan las 3 últimas de actualizar. Las de restaurar se
  quedan todas y se enseñan con su tamaño; borrarlas desde la app queda fuera de este change.

## Migration Plan

Sin migraciones. La primera vez que se abra con una base anterior ya guarda su copia.
