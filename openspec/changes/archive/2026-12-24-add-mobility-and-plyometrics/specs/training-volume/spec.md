## ADDED Requirements

### Requirement: Movilidad y pliometría fuera del volumen
El volumen semanal, planificado y hecho, MUST NOT contar las series de ejercicios de tipo `mobility` o
`plyometric`: no son series de fuerza. El volumen planificado y los informes nuevos SHALL declarar
`metric_version` 2; los informes ya guardados no cambian.

#### Scenario: Rutina con estiramientos
- **WHEN** una rutina tiene 3 series de sentadilla y 2 de estiramiento de cuádriceps
- **THEN** el cuádriceps suma 3 series directas

#### Scenario: Saltos registrados
- **WHEN** el usuario completa 3 series de salto al cajón
- **THEN** el volumen hecho de cuádriceps no cambia
