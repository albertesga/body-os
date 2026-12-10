## ADDED Requirements

### Requirement: Calendario de assessment separado
La app SHALL tener un calendario de assessment con vista semanal y mensual que solo muestra
pruebas de evaluación con su estado, categoría e intensidad. MUST NOT mostrar sesiones de
entrenamiento como elementos, y el calendario de entrenamiento MUST NOT mostrar pruebas.

#### Scenario: Calendarios separados
- **WHEN** el 3 de enero hay una sesión de fuerza y un CMJ programado
- **THEN** el calendario de assessment muestra solo el CMJ y el de entrenamiento solo la sesión

#### Scenario: Aviso informativo
- **WHEN** una prueba máxima cae en un día con sesión de fuerza en el calendario de entrenamiento
- **THEN** la prueba muestra "ese día tienes entrenamiento" sin cambiar nada

### Requirement: Acciones desde el calendario
Desde una prueba del calendario el usuario SHALL poder abrir su ficha y protocolo (con la
comprobación previa si es máxima), registrar el resultado, omitirla o reprogramarla.

#### Scenario: Reprogramar arrastrando o con fecha
- **WHEN** el usuario mueve una prueba del día 2 al día 5
- **THEN** queda programada el día 5 y el reparto del resto no cambia
