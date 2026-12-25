# learn-reports Specification

## Purpose

Informes de un mes o un año y una línea de tiempo con los hitos del usuario.

## Requirements

### Requirement: Informes de mes y de año
Avance SHALL preparar el informe de un mes o de un año con lo hecho, lo recordado, lo usado, las metas y qué conviene
mirar. Un informe guardado MUST NOT cambiar después. SHALL poder guardarse en un fichero.

#### Scenario: Mes con actividad
- **WHEN** prepara el informe de noviembre
- **THEN** ve cada dominio por separado, sin nota global

#### Scenario: Sin datos
- **WHEN** no hubo nada de Humor
- **THEN** dice que no hay datos, no un cero que parezca un mal resultado

### Requirement: Hitos
SHALL haber una línea con los momentos importantes: los que salen de los datos y los que el usuario añade.

#### Scenario: Hito propio
- **WHEN** añade "Primera charla en inglés" con su fecha
- **THEN** aparece en su sitio en la línea
