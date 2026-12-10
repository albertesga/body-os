## Purpose

Registrar señales de recuperación y actividad externa, en local, y mostrar recomendaciones
explicables de ajuste sin cambiar el plan automáticamente.

## ADDED Requirements

### Requirement: Registro de recuperación
El usuario SHALL poder registrar por día: fatiga percibida (1–5), dolor o molestias (0–10,
con zona corporal opcional y nota), calidad del sueño opcional (1–5) y disponibilidad
(disponible, limitada con minutos, no disponible). Para cada entrada de deporte, cardio o
movilidad SHALL poder registrar la intensidad percibida (CR-10, 0–10) y la duración real.
Todos los campos son opcionales salvo la fecha; los datos MUST guardarse solo en local y
validarse en Rust.

#### Scenario: Pádel intenso
- **WHEN** el usuario marca el pádel del martes como completado con intensidad 8 y 100 minutos
- **THEN** la entrada guarda intensidad 8 y duración 6000 s

#### Scenario: Valor inválido
- **WHEN** se intenta guardar fatiga 7
- **THEN** se rechaza con un error de validación

### Requirement: Recomendaciones no automáticas
Tras una actividad de intensidad ≥7 en las 24 h anteriores a una sesión de fuerza pendiente,
fatiga ≥4, sueño ≤2 o disponibilidad limitada, la app SHALL mostrar en esa sesión una
recomendación explicable (p. ej. "considera quitar 1 serie por ejercicio de pierna o
moverla un día") con el dato que la origina y la marca "heurística". La app MUST NOT
reducir, mover ni cancelar sesiones por sí sola; aplicar la recomendación exige una acción
del usuario.

#### Scenario: Pádel antes de la sesión de pierna
- **WHEN** hay pádel completado con intensidad 8 el martes por la tarde y Workout A pendiente el miércoles
- **THEN** Workout A muestra la recomendación con "Pádel ayer, intensidad 8" y la sesión sigue igual

#### Scenario: Sin señales
- **WHEN** no hay registros de recuperación ni actividades intensas
- **THEN** no se muestra ninguna recomendación

### Requirement: Dolor y derivación
Si el usuario registra dolor ≥7 o dolor en la misma zona en 3 registros seguidos, la app
SHALL recomendar no cargar esa zona y consultar a un profesional sanitario, sin diagnosticar.

#### Scenario: Dolor persistente
- **WHEN** el usuario registra dolor de rodilla 5 tres días seguidos
- **THEN** se muestra la recomendación de consultar a un profesional y ningún texto sugiere una causa
