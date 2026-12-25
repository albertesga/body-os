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
  integridad, las claves ajenas, la versión y que el esquema sea exactamente el de esa versión, sin vistas ni disparadores
  ajenos. Después aplica las migraciones que falten.
- **Restaurar en dos pasos**: primero se preparan y comprueban todas las partes; solo si todas valen se guarda la copia
  previa y se reemplazan. Si una falla al reemplazar, se vuelve a la copia previa.
- **Antes de migrar**: `Db::open` mira la versión sin escribir. Si es anterior, guarda la copia y después migra. Si no se
  puede guardar (disco lleno), no migra y lo dice: los datos quedan como estaban y la versión anterior los sigue abriendo.
  Lo mismo en Comida y en Aprender, cada una con la suya.
- **Desde la pantalla de error**: la base que no se abre se aparta con otro nombre, nunca se borra, y la app se reinicia
  con la copia.
- **Nombres dentro del ZIP**: solo se leen los que escribe la app; los de `media/` tienen que ser los nombres aleatorios que
  ella crea. Ningún nombre del fichero decide una ruta.
- **Una palabra**: RESTAURAR, comprobada otra vez en Rust, como en Comida y Aprender.

## Risks / Trade-offs

- Con vídeos el fichero puede ocupar varios GB → se dice cuánto ocupan y se pueden dejar fuera.
- Las copias previas ocupan sitio → se quedan las 3 últimas de actualizar; las de restaurar se enseñan y las borra el usuario.

## Migration Plan

Sin migraciones. La primera vez que se abra con una base anterior ya guarda su copia.
