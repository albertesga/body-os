# goals Specification

## Purpose

Objetivos a largo plazo de habilidad, rendimiento o libres, con hitos, estado, progreso e
historial, y su visualización sin puntos ni competición.

## Requirements

### Requirement: Datos de un objetivo
Cada objetivo SHALL tener título (1–120 caracteres), categoría, tipo (habilidad, rendimiento
o libre), valor inicial, resultado actual, target, unidad, fecha objetivo opcional,
prioridad (alta, media o baja), hitos, historial y estado (activo, en pausa, completado o
abandonado), con valores en SI. Rust MUST validar título, unidad, rango plausible y que la
fecha no sea pasada ni esté a más de 5 años (límite de la app).

#### Scenario: Objetivo libre
- **WHEN** el usuario crea "Plancha 3 min" de tipo libre, unidad s, inicial 60, target 180, prioridad media
- **THEN** se guarda con estado activo, inicial 60 s, target 180 s y progreso 0 %

#### Scenario: Título vacío
- **WHEN** el usuario guarda un objetivo sin título
- **THEN** el comando devuelve un error de validación y no se guarda nada

### Requirement: Tipos y origen de los valores
En un objetivo de habilidad la unidad SHALL ser "etapa", el valor inicial la etapa lograda
más alta al crearlo, el actual la etapa lograda más alta y el target la última etapa. En uno
libre, el actual es el último intento con valor y el target lo fija el usuario con su
sentido (más es mejor o menos es mejor). En uno de rendimiento los valores MUST salir del
objetivo por métrica y de los resultados, según `performance-targets`.

#### Scenario: Nivel de habilidad
- **WHEN** el L-sit tiene logradas las etapas 1, 2 y 3 de 6
- **THEN** el nivel actual es "One-leg L-sit (3/6)" y el próximo hito "Full L-sit"

#### Scenario: Libre con menos es mejor
- **WHEN** un objetivo libre "5 km" en s parte de 1800, target 1500 y el último intento es 1650
- **THEN** el progreso es 50 %

### Requirement: Hitos
Un objetivo de habilidad SHALL usar sus etapas como hitos. Uno libre o de rendimiento SHALL
admitir hasta 10 hitos numéricos entre el valor inicial y el target, que se marcan como
logrados automáticamente cuando el valor actual los alcanza y quedan logrados aunque el
valor baje después.

#### Scenario: Hito numérico alcanzado
- **WHEN** el objetivo "10 pull-ups" libre tiene hitos 3, 5 y 8 y se registra un intento de 5
- **THEN** los hitos 3 y 5 aparecen logrados con su fecha y el próximo hito es 8

### Requirement: Progreso hacia el objetivo
El progreso SHALL ser la fracción del camino entre el valor inicial y el target en el sentido
del objetivo, sin decimales y limitado a 0–100 %. En habilidades MUST ser etapas logradas /
etapas totales, con la aclaración de que no mide la dificultad. Si el actual queda por detrás
del inicial se muestra 0 % y "Más lejos que el punto de partida" (mismo texto que en Progreso).

#### Scenario: Progreso de habilidad
- **WHEN** el handstand tiene 2 de 6 etapas logradas
- **THEN** el progreso es 33 %

### Requirement: Estados y retos completados
El usuario SHALL poder pausar, reanudar, completar y abandonar un objetivo. Completar MUST
guardar la fecha, conservar etapas, hitos, intentos y medios, y dejar el objetivo en solo
lectura salvo reabrirlo. Ningún objetivo se borra. Cuando se logra la última etapa o se
alcanza el target, la app SHALL proponer marcarlo como completado sin hacerlo sola.

#### Scenario: Completar una habilidad
- **WHEN** el usuario logra "Handstand de 10 s" y acepta marcar el objetivo como completado
- **THEN** el objetivo pasa a "Retos completados" con su fecha y sigue mostrando su progresión e intentos

#### Scenario: Reabrir
- **WHEN** el usuario reabre un objetivo completado
- **THEN** vuelve a activo y el historial conserva la completación y la reapertura

### Requirement: Lista y vista de progresión
La pantalla Objetivos SHALL mostrar los objetivos activos y en pausa ordenados por
prioridad y fecha, con el principal destacado, cada uno con próximo hito, fase actual,
progreso, prioridad y fecha objetivo si la tiene, más las secciones "Retos completados" y abandonados. El detalle SHALL mostrar
la progresión como lista de fases según `goal-phase-plans`. La pantalla MUST NOT mostrar
puntos, rachas, rankings, insignias ni comparación con otras personas.

#### Scenario: Lista ordenada
- **WHEN** hay dos objetivos activos de calistenia, uno de prioridad alta y otro baja
- **THEN** aparece primero el de prioridad alta, destacado, con su próximo hito, "Fase k de n" y porcentaje

#### Scenario: Sin gamificación
- **WHEN** el usuario completa tres objetivos
- **THEN** la app no muestra puntos, rachas ni posición en ningún ranking

### Requirement: Historial del objetivo
Cada objetivo SHALL conservar un historial cronológico de creación, cambios de target, fecha o
prioridad, etapas e hitos logrados o desmarcados, edición de la progresión, cambios de estado
e intentos. El historial MUST NOT poder editarse desde la UI.

#### Scenario: Consultar todo el histórico
- **WHEN** el usuario abre un objetivo completado hace un año
- **THEN** ve todos sus eventos e intentos en orden cronológico con fecha local

### Requirement: Detalle por fases
El detalle de un objetivo SHALL mostrar sus fases como un camino en el color de su zona: logradas con fecha de logro, la actual desplegada
con su plan y cuánto falta, y las pendientes plegadas. MUST haber una sola acción destacada, arriba y a la vista: entrenar la fase actual si
tiene ejercicios que se puedan entrenar y, si no, registrar un intento o un resultado. Editar, volver a la pauta de la app y marcar o
desmarcar a mano SHALL estar en "Más opciones".

#### Scenario: Fase actual abierta
- **WHEN** el usuario abre un objetivo con la fase 3 como actual
- **THEN** la fase 3 aparece desplegada con su plan y las demás plegadas

#### Scenario: Una acción principal
- **WHEN** la fase actual, la 4, tiene ejercicios de apoyo que se pueden entrenar
- **THEN** "Entrenar la fase 4" es la acción destacada, bajo el título del objetivo; en la fase siguen "Entrenar esta fase" y "Registrar intento de esta fase", y "Editar plan" está en "Más opciones"

#### Scenario: Objetivo de rendimiento
- **WHEN** el usuario abre un objetivo de sprint cuya fase actual tiene ejercicios de apoyo
- **THEN** solo entrenar la fase está destacada y "Registrar resultado" sigue disponible; sin ejercicios de apoyo, la destacada es "Registrar resultado"

### Requirement: Catálogo visual de retos
Bajo los objetivos activos, la pantalla Objetivos SHALL mostrar los retos disponibles como
tarjetas ilustradas con nombre, nivel y número de fases, filtrables por categoría. Elegir uno
SHALL mostrar su camino por fases antes de crearlo y permitir crearlo solo con valores por
defecto editables.

#### Scenario: Empezar un reto
- **WHEN** el usuario elige L-sit y pulsa "Empezar este reto"
- **THEN** se crea el objetivo activo con sus fases y prioridad media, sin rellenar más campos

#### Scenario: Reto ya activo
- **WHEN** el usuario ya tiene L-sit como objetivo activo
- **THEN** la tarjeta lo indica y abre su detalle en vez de duplicarlo

### Requirement: Crear un objetivo a medida
«Crear uno a mi medida» SHALL empezar por una cifra propia y ofrecer los demás tipos diciendo para qué sirve cada uno. Los retos del catálogo SHALL
seguir pudiéndose adaptar, como uno más de los tipos.

#### Scenario: Una cifra
- **WHEN** abre «Crear uno a mi medida»
- **THEN** ve primero el título, de dónde parte y adónde quiere llegar, no la lista de retos

#### Scenario: Cambiar de tipo
- **WHEN** escribe unos hitos en «Una cifra» y después elige «Una marca de la app»
- **THEN** el objetivo se crea sin esos hitos

#### Scenario: Adaptar un reto
- **WHEN** elige cambiar las fases de un reto
- **THEN** ve los retos por categoría y puede editar sus fases antes de crearlo
