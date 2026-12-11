# sleep-import Specification

## Purpose

Guardar el sueño importado por noche y fuente como estimación del dispositivo, con consentimiento propio y sin juicios sobre él.

## Requirements

### Requirement: Sueño por noche y fuente
El sistema SHALL agrupar las muestras `SleepAnalysis` en sesiones por fuente (hueco ≤ 2 h) y
guardar por noche y fuente los segundos en cama, dormido, por etapa, despierto y el número de
sesiones. La noche SHALL ser el día local del fin de la sesión y el dormido SHALL ser la unión
de los intervalos de sueño, sin contar dos veces los repetidos o solapados.

#### Scenario: Noche con etapas
- **WHEN** una noche trae muestras de en cama y de etapas de un Apple Watch
- **THEN** se guarda una fila con en cama, dormido y cada etapa, y el dormido es el tiempo cubierto por las etapas de sueño

#### Scenario: Muestras repetidas
- **WHEN** la misma muestra de etapa aparece dos veces en el archivo
- **THEN** sus segundos se cuentan una sola vez

#### Scenario: Siesta
- **WHEN** el mismo día local terminan una sesión de noche y una siesta separadas más de 2 h
- **THEN** se suman en la fila de ese día y la fila indica 2 sesiones

#### Scenario: Valor obsoleto
- **WHEN** una muestra usa el valor obsoleto `Asleep`
- **THEN** cuenta como dormido sin etapa

### Requirement: Sin juicio sobre el sueño
El sistema SHALL mostrar el sueño como datos del dispositivo, sin puntuación, objetivo, "calidad"
ni comparación con normas, y SHALL indicar que no diagnostica y que ante problemas de sueño
se consulte a un profesional.

#### Scenario: Texto fijo
- **WHEN** se muestran noches de sueño importadas
- **THEN** aparece el aviso de estimaciones del dispositivo y de consulta a un profesional, y no hay puntuaciones

### Requirement: Consentimiento propio del sueño
El sueño SHALL ser un tipo de dato con casilla propia, sin marcar por defecto, e independiente
del resto.

#### Scenario: Sueño sin consentir
- **WHEN** el usuario importa un export sin marcar «Sueño»
- **THEN** no se guarda ninguna noche y el resultado lo cuenta como no consentido
