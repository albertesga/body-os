# training-calendar Specification

## Purpose

Colocar en un calendario local las sesiones de fuerza y el resto de actividades (deportes,
cardio, movilidad, tests), reprogramarlas y mantener visible el mínimo de dos sesiones de
fuerza por semana.

## Requirements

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

### Requirement: Tipos de entrada del calendario
El calendario SHALL admitir entradas de: fuerza (rutina), pádel y otros deportes, cardio
opcional, movilidad, test programado y día libre marcado. Cada entrada tiene fecha civil
local, título, duración opcional, estado (pendiente, completada, omitida) y nota. Los días
sin entradas SHALL mostrarse como libres.

#### Scenario: Añadir pádel
- **WHEN** el usuario añade pádel el martes 90 minutos
- **THEN** aparece en la vista semanal del martes con su tipo escrito y persiste tras reabrir

### Requirement: Vistas semanal y mensual
La app SHALL ofrecer vista semanal (lunes a domingo) y mensual, navegación entre periodos,
la próxima sesión pendiente destacada, y distinción visible entre completadas, pendientes,
omitidas y días libres. La vista semanal MUST mostrar cuántas sesiones de fuerza tiene la
semana y cuántas están hechas, y avisar cuando no llegue al mínimo de 2.

#### Scenario: Próxima sesión
- **WHEN** hoy es martes y hay Workout B pendiente el jueves
- **THEN** la cabecera muestra "La próxima es la sesión B" con el día

#### Scenario: Contador
- **WHEN** una semana tiene A completada y B pendiente
- **THEN** la vista muestra "2 sesiones de fuerza, 1 hecha"

### Requirement: Reprogramar
El usuario SHALL poder mover una entrada a otro día arrastrando y soltando, y también con
teclado o con un selector de fecha. Una sesión completada MUST NOT poder moverse, omitirse
ni borrarse sin reabrirla antes, y un día MUST NOT tener más de 10 entradas.

#### Scenario: Arrastrar
- **WHEN** el usuario arrastra Workout B del miércoles al jueves
- **THEN** la sesión queda el jueves y el miércoles se muestra libre

#### Scenario: Sin ratón
- **WHEN** el usuario elige "Mover" en Workout B y selecciona el jueves con el teclado
- **THEN** el resultado es el mismo que al arrastrar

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

### Requirement: Completar sesiones de fuerza
Una sesión de fuerza SHALL completarse al finalizar su entrenamiento registrado (ver
`workout-logging`), guardando la versión de rutina usada. El usuario SHALL poder seguir
marcándola completada u omitida con una nota sin registrar series, y entonces guarda la
versión vigente. Una entrada con un entrenamiento cancelado sigue pendiente y SHALL mostrar
"registro parcial".

#### Scenario: Completar sin registro
- **WHEN** el usuario marca Workout A de hoy como completada sin empezar el entrenamiento
- **THEN** aparece como completada, cuenta en el contador de la semana y no tiene series

#### Scenario: Completada con registro
- **WHEN** el usuario finaliza el entrenamiento de Workout A de hoy
- **THEN** la entrada aparece completada con enlace al registro y la opción "Reabrir" no está disponible

#### Scenario: Cancelada
- **WHEN** el usuario cancela el entrenamiento de Workout B tras 4 series
- **THEN** la entrada sigue pendiente con la marca "registro parcial" y cuenta como pendiente en el contador

### Requirement: Entradas con registro protegidas
Una entrada con un entrenamiento en curso o finalizado MUST NOT poder reabrirse, moverse,
omitirse ni completarse a mano (solo editar su nota). Una entrada con cualquier registro,
también cancelado, MUST NOT poder borrarse. Las entradas sin registro siguen las reglas de
"Reprogramar".

#### Scenario: Borrar con registro
- **WHEN** el usuario intenta borrar Workout A completada con registro
- **THEN** se rechaza con "Esta sesión tiene un registro y no se puede borrar." y la entrada se conserva

### Requirement: Hora de una sesión
Una entrada del calendario SHALL poder tener hora a través de su isla de la semana, y Plan SHALL
mostrarla. Mover la entrada o su isla a otro día MUST mover las dos a la vez con las reglas de
"Reprogramar", "Mínimo de dos sesiones de fuerza" y "Entradas con registro protegidas". Borrar la
entrada MUST quitar su isla.

#### Scenario: Mover desde Plan
- **WHEN** "Workout B" tiene isla el jueves a las 18:00 y el usuario la mueve al viernes en Plan
- **THEN** su isla queda el viernes a las 18:00

#### Scenario: Mover desde Semana con aviso
- **WHEN** el usuario cambia el día de la isla de "Workout B" a la semana siguiente y la actual se quedaría con una sesión de fuerza
- **THEN** se pide la misma confirmación que en Plan y, si se cancela, ni la isla ni la sesión cambian

#### Scenario: Con registro
- **WHEN** el usuario intenta mover la isla de una sesión con registro
- **THEN** se rechaza con el mismo mensaje que en Plan

#### Scenario: Cambiar los días fijos
- **WHEN** el usuario guarda otros días fijos y una sesión sigue el mismo día
- **THEN** conserva la hora que tenía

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

### Requirement: Añadir una actividad sin dejar nada a medias
Añadir una actividad a un día SHALL guardarse entera o no guardarse. Si falla, lo que el usuario quitó a mano ese
día MUST seguir quitado.

#### Scenario: Falla al guardar
- **WHEN** no se puede guardar la actividad añadida
- **THEN** la app muestra el error y la semana tipo no vuelve a poner lo que se había quitado ese día

### Requirement: Partidos con resultado en el plan
Un pádel con resultado MUST NOT poder reabrirse ni omitirse desde Plan o la Semana sin quitar antes el resultado. SHALL poder cambiarse de día o
borrarse desde su formulario de partido sin reabrirlo. Cambiar la semana tipo MUST conservar los pádel con datos de partido, y
quitar uno desde Plan MUST pedir confirmación.

#### Scenario: Reabrir con resultado
- **WHEN** intenta reabrir en Plan un partido con resultado
- **THEN** se rechaza, se explica cómo quitar el resultado y este se conserva

#### Scenario: Quitar un partido desde Plan
- **WHEN** pulsa la × de un partido guardado en Plan
- **THEN** se avisa de que también se borran sus datos y solo se quita si lo confirma

#### Scenario: Cambiar los días fijos
- **WHEN** un martes tiene un partido con rivales y quita el pádel de los martes en la semana tipo
- **THEN** ese partido sigue en su martes con sus datos
