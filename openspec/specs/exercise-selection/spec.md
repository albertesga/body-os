# exercise-selection Specification

## Purpose

Elección libre de ejercicios por músculo (referencia, secundarios y alternativas),
favoritos, historial de cambios y cobertura muscular derivada de la selección.

## Requirements

### Requirement: Selección de ejercicios por músculo
El usuario SHALL poder seleccionar uno o varios ejercicios para cada músculo entre los
ejercicios del catálogo o propios en los que ese músculo es principal o secundario. La app
MUST NOT obligar a seleccionar ningún ejercicio concreto ni un número mínimo.

#### Scenario: Seleccionar varios
- **WHEN** el usuario selecciona press de banca, fondos y aperturas con mancuernas para el pectoral mayor
- **THEN** los tres quedan seleccionados para ese músculo y persisten tras reabrir la app

#### Scenario: Ejercicio que no trabaja el músculo
- **WHEN** se intenta seleccionar el curl de bíceps para el cuádriceps
- **THEN** se rechaza con un error de validación y la selección no cambia

#### Scenario: Sin selección
- **WHEN** el usuario no selecciona ningún ejercicio para un músculo
- **THEN** la app no lo exige ni bloquea ninguna otra acción

### Requirement: Roles de la selección
Cada ejercicio seleccionado para un músculo SHALL tener un rol: referencia, secundario o
alternativa. Cada músculo MUST tener como máximo un ejercicio de referencia. Una alternativa
MAY indicar a qué ejercicio seleccionado sustituye.

#### Scenario: Elegir referencia
- **WHEN** el usuario marca la sentadilla trasera como referencia del cuádriceps teniendo ya la prensa como referencia
- **THEN** la sentadilla pasa a ser la referencia y la prensa queda como secundario

#### Scenario: Alternativa
- **WHEN** el usuario añade la sentadilla goblet como alternativa de la sentadilla trasera
- **THEN** aparece como alternativa vinculada a la sentadilla trasera

#### Scenario: Mismo ejercicio en varios músculos
- **WHEN** el usuario elige el press de banca para pectoral mayor y para tríceps braquial
- **THEN** el ejercicio queda seleccionado en ambos músculos, cada uno con su propio rol

### Requirement: Cambios sin perder historial
Cambiar, quitar o cambiar de rol un ejercicio seleccionado SHALL conservar el registro
anterior con sus fechas de inicio y fin. El historial de selecciones de un músculo MUST
poder consultarse.

#### Scenario: Cambiar referencia
- **WHEN** el usuario sustituye el press de banca por el press con mancuernas como referencia
- **THEN** el historial del pectoral muestra el press de banca como referencia con fecha de fin y el press con mancuernas como referencia actual

#### Scenario: Quitar y volver a añadir
- **WHEN** el usuario quita un ejercicio y lo vuelve a seleccionar más tarde
- **THEN** el historial muestra ambos periodos

### Requirement: Favoritos
El usuario SHALL poder marcar y desmarcar ejercicios del catálogo o propios como favoritos,
de forma independiente de la selección, y los favoritos MUST persistir.

#### Scenario: Marcar favorito
- **WHEN** el usuario marca la dominada como favorita y reabre la app
- **THEN** la dominada sigue marcada y aparece con el filtro de favoritos

### Requirement: Cobertura muscular
La app SHALL calcular para cada músculo un nivel de cobertura a partir de la selección
actual: "cubierto" si algún ejercicio de fuerza seleccionado lo tiene como principal, "solo
secundario" si solo participa como secundario en ejercicios seleccionados, y "sin cubrir" en
otro caso. Los estabilizadores, la movilidad y la pliometría MUST NOT contar para la cobertura. El cálculo MUST hacerse en
Rust y no expresarse como volumen ni porcentaje.

#### Scenario: Cubierto por otro músculo
- **WHEN** el único ejercicio seleccionado es el press de banca para el pectoral mayor
- **THEN** el pectoral mayor está cubierto y el tríceps braquial y el deltoides anterior están como solo secundario

#### Scenario: Sin cubrir
- **WHEN** ningún ejercicio seleccionado trabaja los gemelos como principal o secundario
- **THEN** el gastrocnemio aparece como sin cubrir

#### Scenario: Solo un estiramiento
- **WHEN** el usuario elige para los isquiotibiales solo un estiramiento
- **THEN** los isquiotibiales siguen sin cubrir
