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
  integridad, las claves ajenas, la versión y que las tablas, columnas, índices, vistas y disparadores sean exactamente los de
  esa versión, sin ninguno ajeno. Después aplica las migraciones que falten. No compara el texto de cada tabla (sus `CHECK`):
  lo reescribe SQLite al migrar y otra versión suya podría escribirlo distinto y dejar fuera una copia buena. Las partes de Comida y de Aprender pasan por la comprobación
  de sus motores, la misma de sus copias sueltas: todo su esquema y ninguna vista ni disparador ajeno.
- **Restaurar en dos pasos**: primero se preparan y comprueban todas las partes; solo si todas valen se guarda la copia
  previa y se reemplazan. Si una falla al reemplazar, se vuelve a la copia previa; si alguna base estaba tan dañada que no
  entró en ella, la app dice que parte de los datos ha cambiado.
- **Mientras se restaura no se usa nada más**: la pantalla queda tapada, y si aun así algo se guarda después de la copia
  previa, la restauración se para antes de cambiar nada. Con muchos vídeos pueden pasar minutos.
- **Antes de migrar**: al arrancar, `src-tauri` mira la versión de las tres bases sin escribir en ellas. Si alguna es anterior,
  guarda un solo `.planosbackup` con las tres (sin fotos ni vídeos, que no cambian) y después las abre, que es lo que las
  migra. Una copia por actualización y no una por base: así se vuelve a un momento de todo Plan OS. Si no se puede guardar
  (disco lleno), no migra y lo dice: los datos quedan como estaban y la versión anterior los sigue abriendo. Una base antigua
  que está dañada no se copia ni se migra, y una copia incompleta no echa a otra buena.
- **Desde la pantalla de error**: la base que no se abre se aparta con otro nombre, nunca se borra, y la app se reinicia
  con la copia.
- **En el primer arranque**: la configuración inicial enlaza «Tengo una copia de Plan OS», para estrenar ordenador sin
  contestar antes a unas preguntas que la copia ya responde.
- **Nombres dentro del ZIP**: solo se leen los que escribe la app; los de `media/` tienen que ser los nombres aleatorios que
  ella crea. Ningún nombre del fichero decide una ruta, y dos nombres no pueden apuntar a los mismos bytes.
- **Una palabra**: RESTAURAR, comprobada otra vez en Rust, como en Comida y Aprender.

## Risks / Trade-offs

- Con vídeos el fichero puede ocupar varios GB → se dice cuánto ocupan y se pueden dejar fuera.
- Las copias previas ocupan sitio → se quedan las 3 últimas de actualizar. Las de restaurar se
  quedan todas y se enseñan con su tamaño, y el usuario las borra una a una.
- Un corte de luz justo entre el cambio de una base y el de la siguiente (menos de un segundo) deja las tres en momentos
  distintos → la copia previa ya está guardada y se vuelve a ella; la app no lo detecta sola.

## Migration Plan

Sin migraciones. La primera vez que se abra con una base anterior ya guarda su copia.
