## ADDED Requirements

### Requirement: Más objetivos medibles
La app SHALL ofrecer plantillas para sentadilla, peso muerto (convencional y sumo), press militar, hip thrust, fondos,
plancha frontal y perímetro de cintura, enlazadas a métricas o ejercicios existentes. MUST NOT
sugerir valores ideales de peso o cintura.

#### Scenario: Objetivo de peso muerto
- **WHEN** el usuario elige peso muerto y escribe 140 kg
- **THEN** el objetivo parte de su máximo estimado actual y muestra cuánto falta

#### Scenario: Cintura sin juicio
- **WHEN** el usuario elige perímetro de cintura
- **THEN** escribe su propio valor y la app no propone ninguno

#### Scenario: La cintura se mide
- **WHEN** el usuario abre su objetivo de cintura
- **THEN** la acción principal es "Apuntar medida" y no se le pide registrar intentos
