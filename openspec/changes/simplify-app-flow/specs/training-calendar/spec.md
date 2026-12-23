## MODIFIED Requirements

### Requirement: Patrón semanal y sesiones programadas
El usuario SHALL poder definir un patrón semanal (qué rutina o actividad va cada día). Al
generar el plan, la app SHALL proponer un patrón que alterna Workout A y Workout B en días
disponibles del perfil: tres días (A, B, A) si caben con al menos uno libre entre cada dos, y
si no, dos días lo más separados posible (heurística). SHALL crear las sesiones de las próximas
12 semanas. Cambiar el patrón MUST actualizar solo las sesiones futuras pendientes que no se
hayan movido a mano.

#### Scenario: Patrón propuesto
- **WHEN** los días disponibles son lunes, miércoles y jueves y se genera el plan
- **THEN** se propone Workout A el lunes y Workout B el miércoles o el jueves

#### Scenario: Tres días separados
- **WHEN** los días disponibles son lunes, miércoles y viernes y se genera el plan
- **THEN** se propone Workout A el lunes, Workout B el miércoles y Workout A el viernes

#### Scenario: Sesión movida no se pisa
- **WHEN** el usuario movió la sesión B de una semana al viernes y luego cambia el patrón
- **THEN** esa sesión sigue en viernes
