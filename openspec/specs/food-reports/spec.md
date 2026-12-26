# food-reports Specification

## Purpose

Ver la evolución de lo comido y sacar informes en PDF o CSV que dicen qué datos faltan.

## Requirements

### Requirement: Evolución
Nutrición SHALL mostrar, por el periodo elegido, la media de energía y proteína de los días con registros, cuántos días
fueron, los platos y alimentos más repetidos y en cuántos días cada objetivo quedó cerca. MUST NOT dar una nota ni sumar
objetivos en uno.

#### Scenario: Días sin apuntar
- **WHEN** apuntó 20 de 30 días
- **THEN** la media es de esos 20 y lo dice

#### Scenario: Poco registrado
- **WHEN** el periodo no tiene registros
- **THEN** explica qué hace falta, sin gráficos vacíos

### Requirement: Informes
SHALL poder leer un informe de una semana o un mes y guardarlo en PDF o CSV donde elija. SHALL decir qué días están
incompletos, qué valores son parciales y que no es una valoración médica. MUST salir de lo registrado: corregir un
alimento MUST NOT cambiar un informe pasado.

#### Scenario: Guardar en PDF
- **WHEN** guarda el informe de diciembre en PDF
- **THEN** el fichero tiene las mismas cifras que la pantalla y se leen las tildes

#### Scenario: Cancelar
- **WHEN** cierra el diálogo
- **THEN** no se escribe nada

#### Scenario: Plan y realidad
- **WHEN** lee el informe de una semana
- **THEN** ve qué comidas planificadas comió, cuáles cambió y cuáles no apuntó
