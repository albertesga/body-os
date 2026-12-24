## ADDED Requirements

### Requirement: Ejercicios del plan primero
Sin filtros activos, la galería SHALL empezar con los ejercicios de las rutinas activas del
usuario, sin repetirlos, y seguir con el resto. Al filtrar o buscar SHALL mostrarse una sola lista.
Si el plan no se puede leer o no tiene ejercicios, la galería MUST mostrarse sin esa sección.

#### Scenario: Con plan
- **WHEN** el usuario tiene una rutina con press de banca y dominada y abre Ejercicios
- **THEN** "En tu plan" muestra esos dos primero y el resto aparece debajo sin repetirlos

#### Scenario: Buscar
- **WHEN** el usuario escribe "sentadilla"
- **THEN** ve una sola lista con los resultados
