## ADDED Requirements

### Requirement: El estudio ocupa sitio
Las sesiones de estudio con hora SHALL contar como tiempo ocupado al proponer horas de los entrenos y sumar en el tiempo
del tema Aprender, junto a sus islas. Una sesión saltada o descartada MUST NOT hacer ninguna de las dos cosas. Copiar a
la próxima semana MUST NOT copiar sesiones de estudio.

#### Scenario: Proponer horas con estudio
- **WHEN** hay Inglés de 19:00 a 19:20 y se propone hora para un entreno ese día
- **THEN** la propuesta no coincide con ese tramo

#### Scenario: Tiempo de Aprender
- **WHEN** hay una isla de Aprender de 60 minutos y dos sesiones de 15
- **THEN** el tema Aprender suma 1 h 30 min
