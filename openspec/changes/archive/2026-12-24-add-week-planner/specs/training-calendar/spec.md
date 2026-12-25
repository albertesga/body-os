## ADDED Requirements

### Requirement: Hora de una sesión
Una entrada del calendario SHALL poder tener hora a través de su isla de la semana, y Plan SHALL
mostrarla. Mover la entrada o su isla a otro día MUST mover las dos a la vez con las reglas de
"Reprogramar", "Mínimo de dos sesiones de fuerza" y "Entradas con registro protegidas". Borrar la
entrada MUST quitar su isla.

#### Scenario: Mover desde Plan
- **WHEN** "Workout B" tiene isla el jueves a las 18:00 y el usuario la mueve al viernes en Plan
- **THEN** su isla queda el viernes a las 18:00

#### Scenario: Mover desde Semana con aviso
- **WHEN** el usuario cambia el día de la isla de "Workout B" a la semana siguiente y la actual se quedaría con una sesión de fuerza
- **THEN** se pide la misma confirmación que en Plan y, si se cancela, ni la isla ni la sesión cambian

#### Scenario: Con registro
- **WHEN** el usuario intenta mover la isla de una sesión con registro
- **THEN** se rechaza con el mismo mensaje que en Plan

#### Scenario: Cambiar los días fijos
- **WHEN** el usuario guarda otros días fijos y una sesión sigue el mismo día
- **THEN** conserva la hora que tenía
