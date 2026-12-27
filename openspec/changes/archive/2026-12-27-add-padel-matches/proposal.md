## Why

El pádel ya se puede poner en el plan, pero solo como una actividad con título y duración. No hay dónde apuntar contra quién se
juega, cómo fue ni el resultado, ni una lista de partidos.

## What Changes

- **Pantalla «Partidos»**, en Cuerpo: próximos, los que esperan resultado y los jugados, con «Añadir partido» a la vista.
- **Un partido** lleva día, hora (opcional), duración, rivales, descripción y resultado. Vale para uno futuro, uno de hoy o uno ya jugado.
- **Resultado**: los juegos de cada set, de los que sale si se ganó, o solo ganado, perdido o empate. Se añade, corrige o quita cuando se quiera.
- **Un partido es una entrada más del plan**: se ve en Plan, en Hoy y, si tiene hora, en la Semana. Desde esos tres sitios se abre el mismo formulario.

## Capabilities

### New Capabilities
- `padel-matches`: partidos de pádel, su resultado y su pantalla.

### Modified Capabilities
- `training-calendar`: un partido con resultado se corrige o se borra desde su formulario, y no se reabre sin quitar antes el resultado.

## Impact

- **Datos y migraciones**: migración 0019, que añade la tabla `padel_match`. No cambia ni borra nada de lo guardado. Entra sola en la copia de todo.
- **Comandos nuevos**: `list_padel_matches`, `get_padel_match`, `save_padel_match` y `delete_padel_match`. Sin permisos de sistema ni conexiones nuevas.
- **Google Calendar**: se publica como hasta ahora, solo «Pádel» con su hora. Rivales, descripción y resultado no salen de la app.

## Suposiciones

- El compañero y el sitio van en la descripción: no tienen campo propio.
- Solo pádel. Otros deportes siguen como actividades sueltas.

## Fuera de alcance

- Estadísticas de victorias, ranking y rivales como fichas con historial.
