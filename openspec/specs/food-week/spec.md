# food-week Specification

## Purpose

Tener las comidas en la misma Semana que el entrenamiento y las islas: rellenarla, mover comidas y registrar
lo que de verdad se ha comido.

## Requirements

### Requirement: Comidas en la semana
Las comidas planificadas SHALL verse en Semana en su día y hora, con el color de Comida y su nombre, y
distinguirse si están comidas o saltadas. Abrir una SHALL enseñar su foto, sus raciones, "Cocinar",
"Cambiar" y "Ya me la he comido".

#### Scenario: Comida planificada
- **WHEN** el jueves a las 14:00 hay salmón teriyaki
- **THEN** la columna del jueves lo muestra a las 14:00 y ocupa 30 minutos

### Requirement: Mover una comida
Una comida pendiente SHALL poder moverse a otro día u hora arrastrando o con el teclado, en pasos de 15
minutos, y con el formulario a la hora exacta que se escriba, conservando la receta y las raciones. Una comida registrada MUST NOT moverse. Su
duración MUST NOT poder alargarse.

#### Scenario: Cambiar de día
- **WHEN** arrastra la cena del jueves al viernes a las 20:30
- **THEN** la cena está el viernes a las 20:30 y sigue siendo una cena

#### Scenario: Ya comida
- **WHEN** intenta mover una comida registrada
- **THEN** no se mueve

### Requirement: Rellenar la semana
Un botón SHALL rellenar las franjas vacías desde hoy con recetas aptas y raciones ajustadas al objetivo de
cada comida. MUST NOT cambiar lo que ya hay. "Otra propuesta" SHALL pedir confirmación y cambiar solo lo
propuesto por la app que siga pendiente.

#### Scenario: Semana vacía
- **WHEN** pulsa "Crear mis comidas" un miércoles
- **THEN** cada franja vacía de miércoles a domingo tiene una receta apta, y lunes y martes siguen vacíos

#### Scenario: Otra propuesta
- **WHEN** eligió a mano la cena del viernes y pide otra propuesta
- **THEN** esa cena no cambia

#### Scenario: Ninguna encaja
- **WHEN** ninguna receta cumple las restricciones
- **THEN** la app lo dice y no da la semana por creada

### Requirement: Registrar lo comido
Marcar una comida como comida SHALL guardar una copia de sus alimentos y valores que no cambia después.
Deshacer SHALL anular el registro sin borrarlo y devolver la comida a pendiente.

#### Scenario: Deshacer
- **WHEN** marca la cena por error y pulsa "Deshacer"
- **THEN** la cena vuelve a pendiente y no cuenta en el día

### Requirement: Quitar una comida se puede deshacer
Quitar una comida de la semana SHALL poder deshacerse, sea una receta o un plato propio, y volver igual que estaba: su día,
hora, raciones y versión del plato, también si el plato se ha archivado o cambiado después o la comida estaba saltada.

#### Scenario: Plato propio
- **WHEN** quita su "Lentejas de la abuela" del martes y pulsa "Deshacer"
- **THEN** vuelve al martes, a la misma hora y con las mismas raciones

#### Scenario: Saltada
- **WHEN** quita una comida que había saltado, archiva el plato y pulsa "Deshacer"
- **THEN** vuelve saltada y con la versión del plato que tenía
