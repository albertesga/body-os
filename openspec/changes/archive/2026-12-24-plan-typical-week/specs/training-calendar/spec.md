## ADDED Requirements

### Requirement: Añadir y quitar con un toque
En las vistas "Semana a semana" y "Semana tipo", cada día SHALL tener un botón para añadir que ofrece pádel de 90
minutos, cada rutina con su dibujo, cardio y día libre con un solo toque, y un formulario plegado para otra
actividad o duración. Cada actividad que se pueda borrar SHALL llevar a la vista su botón para quitarla.

#### Scenario: Pádel en dos toques
- **WHEN** el usuario pulsa añadir en el martes y toca "Pádel"
- **THEN** el martes tiene pádel de 90 minutos sin haber escrito nada

#### Scenario: Quitar
- **WHEN** pulsa quitar en el pádel del martes
- **THEN** ese martes queda libre y los demás martes no cambian

### Requirement: Semana tipo
La vista "Semana tipo" SHALL mostrar el patrón semanal como siete días y guardar cada cambio al hacerlo,
aplicándolo desde hoy. MUST avisar si tiene menos de 2 sesiones de fuerza.

#### Scenario: Días de pádel fijos
- **WHEN** el usuario añade pádel al martes y al jueves en "Semana tipo"
- **THEN** todos los martes y jueves desde hoy tienen pádel en el calendario

### Requirement: Cambiar los ejercicios de un solo día
El usuario SHALL poder cambiar los ejercicios de una sesión pendiente solo para ese día, con las mismas
reglas que una rutina, o cambiar la rutina para siempre desde el mismo sitio. La sesión cambiada SHALL
distinguirse a la vista y poder volver a la rutina. Una sesión en curso o terminada MUST NOT cambiarse.

#### Scenario: Solo este día
- **WHEN** el usuario quita la sentadilla de la sesión A de este lunes y elige "Solo este día"
- **THEN** ese lunes va sin sentadilla y la rutina y los demás lunes la conservan

#### Scenario: Para siempre
- **WHEN** hace el mismo cambio y elige cambiar la rutina
- **THEN** se guarda una versión nueva de la rutina y todos los lunes pendientes la usan

#### Scenario: Volver a la rutina
- **WHEN** elige volver a la rutina en una sesión cambiada
- **THEN** la sesión vuelve a llevar los ejercicios de la rutina

## MODIFIED Requirements

### Requirement: Patrón semanal y sesiones programadas
El usuario SHALL poder definir un patrón semanal (qué va cada día). Al generar el plan, la app SHALL proponer
un patrón que alterna Workout A y Workout B en días disponibles del perfil: tres días (A, B, A) si caben con al
menos uno libre entre cada dos, y si no, dos lo más separados posible (heurística). SHALL crear las sesiones de
las próximas 12 semanas. Cambiar el patrón MUST conservar lo hecho, lo movido, lo cambiado y lo quitado a
mano en una semana.

#### Scenario: Patrón propuesto
- **WHEN** los días disponibles son lunes, miércoles y jueves y se genera el plan
- **THEN** se propone Workout A el lunes y Workout B el miércoles o el jueves

#### Scenario: Tres días separados
- **WHEN** los días disponibles son lunes, miércoles y viernes y se genera el plan
- **THEN** se propone Workout A el lunes, Workout B el miércoles y Workout A el viernes

#### Scenario: Sesión movida no se pisa
- **WHEN** el usuario movió la sesión B de una semana al viernes y luego cambia el patrón
- **THEN** esa sesión sigue en viernes

#### Scenario: Lo quitado no vuelve
- **WHEN** el usuario quita el pádel de este martes y luego añade cardio al miércoles en la semana tipo
- **THEN** este martes sigue sin pádel y los siguientes lo mantienen

#### Scenario: Sin repetidas
- **WHEN** el usuario añade pádel a este martes y después a todos los martes en la semana tipo
- **THEN** este martes tiene un solo pádel

#### Scenario: Volver a poner una actividad
- **WHEN** quita el pádel de la semana tipo y lo vuelve a añadir
- **THEN** aparece en todas las semanas, también en la que lo había quitado a mano

### Requirement: Mínimo de dos sesiones de fuerza
La app SHALL avisar cuando una semana tenga menos de 2 sesiones de fuerza no omitidas. Una sesión con rutina
cuenta como de fuerza si al menos la mitad de sus ejercicios no son de movilidad ni de pliometría (criterio de
producto). Borrar, omitir o mover una que deje su semana por debajo de 2 MUST pedir confirmación y ofrecer
otro día. La app MUST NOT impedir la decisión del usuario.

#### Scenario: Omitir con confirmación
- **WHEN** el usuario omite Workout A en una semana con solo A y B
- **THEN** se pide confirmación, se ofrece reprogramarla y, si confirma, la semana muestra "1 sesión de fuerza" y que está por debajo del mínimo recomendado de 2

#### Scenario: Moverla en lugar de omitirla
- **WHEN** en esa confirmación el usuario elige otro día de la misma semana
- **THEN** la sesión se mueve a ese día, sigue pendiente y la semana mantiene 2 sesiones sin aviso

#### Scenario: Rutina de movilidad
- **WHEN** la semana tiene la sesión A y una rutina con seis ejercicios de movilidad
- **THEN** la semana cuenta 1 sesión de fuerza, y quitar la de movilidad no pide confirmación
