## Context

`WeekScreen` ya resuelve arrastrar, teclado, paneles, propuestas y deshacer sobre la semana. Todas las reglas y validaciones están en Rust.

## Decisions

- **Un modo de `WeekScreen`, no otra cuadrícula**: con `prep`, cambian la cabecera (título, semana y pasos) y lo que muestra la columna
  lateral cuando no hay nada abierto (el paso en vez del resumen). Así todo lo que se añade se puede mover, abrir y quitar ahí mismo.
- **Los pasos no se desmontan** al abrir una isla: se ocultan, para no perder lo escrito.
- **Rust y frontend**: sin cambios en Rust. Comandos usados: `get_week`, `save_island`, `save_theme`, `save_padel_match`, `propose_week`,
  `apply_week_proposal`, `propose_study_week`, `save_study_block` y `fill_meal_week`.
- **Repetir** usa `save_island` por isla, porque `copy_week` las copia todas. Las reglas de qué se ofrece son las de `copy_week`. Si una
  falla, las anteriores quedan guardadas, se ven, y el error se dice.
- **Varios días** es una llamada por día; cada día guardado se desmarca, así reintentar no duplica.
- **El pádel sin hora no se propone** en este modo: su hora la pone la pista, no la app. `propose_week` sí le reserva un hueco al calcular;
  el paso lo dice y ofrece ponerle hora antes. Quitarlo del cálculo cambiaría la firma del comando.
- **Semana de destino**: la que se mira si es futura; el domingo, la siguiente; si no, la actual.

## Capabilities, permisos y CSP

Ninguno.

## Migraciones

Ninguna.

## Risks

- Con Comida o Aprender sin configurar, su paso lo dice y lleva a configurarlo; no bloquea el resto.
