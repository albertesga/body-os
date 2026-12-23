## RENAMED Requirements
- FROM: `### Requirement: Dashboard como pantalla de inicio`
- TO: `### Requirement: Rendimiento dentro de Progreso`

## MODIFIED Requirements

### Requirement: Rendimiento dentro de Progreso
Progreso SHALL abrir con un resumen en lenguaje llano: ejercicios que suben, se mantienen o
bajan, la evolución del ejercicio elegido y los últimos entrenamientos. El mapa corporal con
capa de rendimiento y los cinco paneles de dimensión SHALL estar en "Mi cuerpo". Todos los
datos MUST salir de los registros guardados; sin datos, cada sección MUST decirlo en lugar de
mostrar valores de ejemplo.

#### Scenario: Primer uso sin datos
- **WHEN** el usuario no ha registrado entrenamientos ni evaluaciones
- **THEN** Progreso dice que aparecerá tras el primer entrenamiento, no dibuja ningún gráfico y "Mi cuerpo" muestra los cinco paneles con "falta por medir"

#### Scenario: Datos reales
- **WHEN** el usuario registró 74,2 kg de peso ayer
- **THEN** la tarjeta "Peso" de composición corporal en "Mi cuerpo" muestra 74,2 kg como valor actual con su fecha

## ADDED Requirements

### Requirement: 1RM estimado y ejercicios sin carga externa
En el resumen de Progreso el 1RM MUST aparecer como estimado. Los ejercicios sin carga externa
SHALL ofrecer su evolución por repeticiones o tiempo, sin afirmar una tendencia.

#### Scenario: Solo dominadas
- **WHEN** el usuario solo ha registrado dominadas sin lastre
- **THEN** puede abrir su gráfico y Progreso no dice que suba ni que baje
