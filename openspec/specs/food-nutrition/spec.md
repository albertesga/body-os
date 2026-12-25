# food-nutrition Specification

## Purpose

Comparar lo comido y lo planificado en la semana con el objetivo diario, sin diagnosticar ni juzgar.

## Requirements

### Requirement: Semana frente al objetivo
Nutrición SHALL mostrar la energía y la proteína de cada día de la semana frente al objetivo de ese día,
separando lo comido de lo planificado con algo más que el color. MUST decir cuándo un valor está incompleto
por falta de datos, sin tratarlo como cero.

#### Scenario: Día a medias
- **WHEN** hoy ha comido el desayuno y quedan dos comidas planificadas
- **THEN** la barra de hoy distingue lo comido de lo planificado y se lee el total de ambos

#### Scenario: Dato que falta
- **WHEN** una comida tiene un alimento sin proteína conocida
- **THEN** la proteína del día aparece como parcial

### Requirement: Sin diagnóstico
Nutrición MUST NOT juzgar un día como bueno o malo ni diagnosticar. El aviso de que no sustituye a un
profesional SHALL verse sin desplegar nada.

#### Scenario: Por encima del objetivo
- **WHEN** un día supera la energía objetivo
- **THEN** se ve la diferencia en kcal, sin mensaje de fallo

### Requirement: Detalle de un día
Al abrir un día SHALL verse lo registrado con su hora, lo pendiente, la energía por macronutriente, los grupos de
alimentos, la fibra y los micronutrientes frente al objetivo de ese día. Lo pesado, lo estimado y lo planificado MUST
distinguirse con texto. Un micronutriente SHALL decir de cuántos alimentos hay dato y MUST NOT llamarse carencia.

#### Scenario: Dato de algunos alimentos
- **WHEN** solo 1 de 4 alimentos tiene vitamina D, con 2 µg
- **THEN** lee "al menos 2 µg, dato de 1 de 4 alimentos"

#### Scenario: Sin objetivo
- **WHEN** no ha fijado objetivo de calcio
- **THEN** ve la cantidad, sin porcentaje

#### Scenario: Falta apuntar
- **WHEN** queda una comida sin registrar ni saltar
- **THEN** el día dice que está incompleto
