## MODIFIED Requirements

### Requirement: Final de sesión
Al completar la última serie, la app SHALL mostrar un resumen con la barra cargada, un disco por
ejercicio hecho, las series, la duración y las mejores marcas de esa sesión calculadas en Rust, y
ofrecer las decisiones de progresión. Una marca sin carga externa MUST expresarse en repeticiones o
tiempo, no como "0 kg". Una marca estimada sin RIR MUST decirlo. Si la sesión estuvo abierta más de
6 h (criterio de producto), el resumen no muestra la duración: no dice cuánto se entrenó.

#### Scenario: Ninguna serie hecha
- **WHEN** el usuario salta todos los ejercicios
- **THEN** la app no da la sesión por hecha y ofrece volver a la lista o salir dejándola pendiente

#### Scenario: Sesión terminada
- **WHEN** el usuario completa la última serie y confirma
- **THEN** la sesión se cierra, aparece el resumen y Hoy la marca como hecha

#### Scenario: Dominadas sin lastre
- **WHEN** el usuario hace dominadas sin lastre de 6 y 7 repeticiones
- **THEN** el resumen y el objetivo de la próxima vez hablan de repeticiones, sin "0 kg"

#### Scenario: Sesión olvidada abierta
- **WHEN** el usuario termina a las 20:00 una sesión que empezó a las 8:00
- **THEN** el resumen muestra las series sin duración
