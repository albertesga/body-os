# food-templates Specification

## Purpose

Repetir comidas y guardar un día o una semana como plantilla para volver a usarlos.

## Requirements

### Requirement: Repetir una comida
Una comida de la Semana SHALL poder copiarse a otros días, en su misma franja, con las mismas raciones. MUST NOT quitar
lo que haya allí sin decirlo antes.

#### Scenario: El mismo desayuno
- **WHEN** repite el desayuno del lunes de martes a viernes
- **THEN** los cuatro días lo tienen

#### Scenario: Franja ocupada
- **WHEN** el jueves ya tiene desayuno
- **THEN** la app lo dice y deja elegir entre conservarlo o cambiarlo

### Requirement: Plantillas
SHALL poder guardarse las comidas de un día o de una semana como plantilla con nombre, y usarla de 1 a 12 semanas, o un
día en los días de la semana elegidos. SHALL rellenar solo las franjas vacías, salvo que el usuario pida cambiar las
pendientes. Lo registrado MUST NOT cambiar.

#### Scenario: Usar una semana
- **WHEN** usa "Semana de volumen" la semana que viene, que tiene la cena del viernes puesta
- **THEN** se rellena todo menos esa cena

#### Scenario: Plato que ya no encaja
- **WHEN** la plantilla lleva algo que ahora tiene excluido
- **THEN** esa franja queda vacía y la app dice por qué

#### Scenario: Borrar una plantilla
- **WHEN** borra una plantilla ya usada
- **THEN** las comidas que puso siguen en la Semana
