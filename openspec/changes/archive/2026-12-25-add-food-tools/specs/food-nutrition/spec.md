## ADDED Requirements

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
