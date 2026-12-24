## ADDED Requirements

### Requirement: Las comidas ocupan sitio
Las comidas planificadas SHALL contar como tiempo ocupado al proponer horas y sumar en el tiempo del tema
Comida, junto a sus islas. Una comida saltada MUST NOT hacer ninguna de las dos cosas. Copiar a la próxima
semana MUST NOT copiar comidas.

#### Scenario: Proponer horas con comidas
- **WHEN** hay cena a las 21:00 y se propone hora para una sesión ese día
- **THEN** la propuesta no coincide con el tramo de 21:00 a 21:30

#### Scenario: Tiempo de Comida
- **WHEN** hay una isla de Comida de 75 minutos y dos comidas planificadas
- **THEN** el tema Comida suma 2 h 15 min
