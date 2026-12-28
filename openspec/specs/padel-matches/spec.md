# padel-matches Specification

## Purpose

Apuntar partidos de pádel, futuros y ya jugados, con rivales, descripción y resultado, como parte del plan y sin que esos datos salgan de la app.

## Requirements

### Requirement: Añadir y editar partidos
El usuario SHALL poder añadir un partido de pádel de cualquier día, pasado, de hoy o futuro, con hora opcional, duración, rivales y descripción
opcionales, y cambiar o borrar cualquiera de ellos después. Al terminar MUST persistir tras reabrir. Las validaciones MUST repetirse en Rust y un
error MUST NOT dejar nada a medias.

#### Scenario: Partido futuro
- **WHEN** añade un partido el sábado que viene a las 10:00 contra «Ana y Luis»
- **THEN** sale en Próximos con sus rivales, y en Plan y en la Semana ese sábado a las 10:00

#### Scenario: Partido ya jugado
- **WHEN** añade un partido de la semana pasada con rivales, descripción y resultado 6-4 6-3
- **THEN** sale en Jugados como ganado, con todo lo escrito

#### Scenario: Sin hora
- **WHEN** guarda un partido sin hora
- **THEN** se guarda, sale en su día en Plan y no ocupa sitio en la Semana

#### Scenario: Pádel que ya estaba en el plan
- **WHEN** el martes ya tiene un pádel sin hora y añade un partido ese martes a las 19:00
- **THEN** el martes sigue con un solo pádel, a las 19:00 y con los datos del partido

#### Scenario: Borrar
- **WHEN** pulsa borrar en un partido jugado y lo confirma
- **THEN** desaparece de Partidos, de Plan y de la Semana

### Requirement: Resultado de un partido
Un partido de hoy o pasado SHALL admitir resultado al crearlo o más tarde: los juegos de cada set o solo ganado, perdido o empate. Con sets, quién
ganó MUST salir de ellos. Añadirlo MUST marcar el partido como hecho y quitarlo, dejarlo pendiente. Un partido futuro MUST NOT admitir resultado.

#### Scenario: Añadir el resultado después
- **WHEN** abre un partido de ayer sin resultado y escribe 6-4 3-6 7-5
- **THEN** pasa a Jugados como ganado y su actividad queda hecha en Plan

#### Scenario: Solo si se ganó
- **WHEN** marca «Perdido» sin escribir los sets
- **THEN** queda en Jugados como perdido

#### Scenario: Set a medio escribir
- **WHEN** escribe solo los juegos de una de las dos parejas en un set
- **THEN** se rechaza, se dice en ese campo y no cambia nada

#### Scenario: Partido futuro
- **WHEN** se intenta guardar un resultado en un partido de mañana
- **THEN** se rechaza y se explica por qué

### Requirement: Pantalla de partidos
La app SHALL tener una pantalla «Partidos» con los próximos por fecha, los pasados sin resultado y los jugados, del más reciente al más antiguo. Un
partido pasado sin resultado MUST NOT mostrarse como ganado ni como perdido. Ganado, perdido y empate MUST distinguirse con texto, no solo con color.

#### Scenario: Falta el resultado
- **WHEN** pasa el día de un partido y no se ha escrito el resultado
- **THEN** sale en «Falta el resultado» con un botón para añadirlo

#### Scenario: Ninguno
- **WHEN** no hay partidos
- **THEN** la pantalla lo dice y ofrece añadir el primero

### Requirement: El partido desde el resto de la app
Un pádel SHALL poder abrirse como partido desde Plan, la Semana y Hoy, también si se añadió antes de existir los partidos o viene de la semana tipo.

#### Scenario: Desde la Semana
- **WHEN** abre la isla de un pádel y pulsa «Datos del partido»
- **THEN** ve el formulario del partido y lo que guarde se ve al volver

#### Scenario: Hoy
- **WHEN** hoy hay un partido y es lo principal de Hoy
- **THEN** ve contra quién juega, si lo escribió, y puede apuntar el resultado

### Requirement: Los datos del partido no salen de la app
Rivales, descripción y resultado MUST NOT publicarse en el calendario del Mac: allí solo van el título de la actividad y su hora.

#### Scenario: Calendario conectado
- **WHEN** se sincroniza un partido con rivales, descripción y resultado
- **THEN** su evento se titula «Pádel» y no lleva ninguno de los tres
