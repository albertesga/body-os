## ADDED Requirements

### Requirement: Bloques con objetivo y RIR por semana
El usuario SHALL poder crear un bloque con fecha de inicio, duración en semanas (1–16),
objetivo y RIR objetivo por semana (p. ej. 3, 2, 2, 1). Durante el bloque, la prescripción
mostrada de cada sesión SHALL usar el RIR de su semana. Solo un bloque activo a la vez.

#### Scenario: RIR por semana
- **WHEN** un bloque de 4 semanas tiene RIR 3, 2, 2, 1 y la sesión cae en la semana 4
- **THEN** la sesión muestra RIR objetivo 1

### Requirement: Descargas voluntarias
El usuario SHALL poder marcar una semana como descarga. La app SHALL mostrar entonces una
prescripción reducida propuesta (≈40–50 % menos series, heurística) en las sesiones de esa
semana, sin modificar las rutinas. Las descargas MUST NOT programarse automáticamente; la app
MAY sugerirlas como opción, marcadas como heurística.

#### Scenario: Semana de descarga
- **WHEN** el usuario marca como descarga una semana con Workout A de 3 series por ejercicio
- **THEN** la sesión de esa semana muestra 2 series propuestas y la rutina A sigue con 3
