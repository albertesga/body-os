# goal-progress-remaining Specification

## Purpose

Cuánto falta para cumplir un objetivo: por fase, en total y, en habilidades, una
estimación de tiempo según el ritmo propio, sin promesas.

## Requirements

### Requirement: Cuánto falta en la fase
Cada fase SHALL mostrar su estado (lograda con fecha, actual o pendiente). En una fase de
habilidad con criterio numérico, la actual MUST mostrar la mejor marca de los intentos de esa
etapa con valor, lo que falta hasta el criterio y el porcentaje (0–100, sin decimales). Sin
criterio numérico SHALL mostrar "Márcala al lograrla". En fases numéricas MUST mostrar lo que
falta del tramo en la unidad del objetivo.

#### Scenario: Hold por debajo del criterio
- **WHEN** en "L-sit de 10 segundos" los intentos con valor son 4 s y 6 s
- **THEN** la fase muestra "Mejor 6 s de 10 s · faltan 4 s (60 %)"

#### Scenario: Sin intentos
- **WHEN** la fase actual tiene criterio de 5 repeticiones y no hay intentos
- **THEN** muestra "Aún sin marca · objetivo 5 reps"

### Requirement: Cuánto falta en total
La cabecera del objetivo SHALL mostrar "Fase k de n" y cuántas fases quedan, el progreso
existente y, en objetivos numéricos, la distancia al target en su unidad (0 si se alcanzó).

#### Scenario: Habilidad a mitad
- **WHEN** el handstand tiene 3 de 6 etapas logradas
- **THEN** la cabecera muestra "Fase 4 de 6 · quedan 3 fases" y 50 %

#### Scenario: Libre menos es mejor
- **WHEN** un objetivo libre de 5 km parte de 1800 s, target 1500 s y actual 1650 s
- **THEN** muestra "Faltan 150 s"

### Requirement: Estimación por ritmo propio
Con al menos 2 fases logradas tras crear el objetivo y 7 días o más entre la creación y el
último logro, la app SHALL estimar el tiempo restante (media de días por fase × fases
restantes, en semanas) con el texto "Estimación según tu ritmo hasta ahora, no es una
promesa", y MUST avisar si supera la fecha objetivo. En otro caso, o en objetivos
numéricos, MUST NOT estimar.

#### Scenario: Estimación
- **WHEN** un objetivo creado hace 60 días tiene 2 de 6 fases logradas, la última hace 0 días
- **THEN** muestra "Unas 17 semanas" (30 días × 4 fases = 120 días) con el rótulo de estimación

#### Scenario: Pocos datos
- **WHEN** solo hay 1 fase lograda
- **THEN** muestra "Aún no hay datos para estimar"

#### Scenario: Fases marcadas al rellenar el pasado
- **WHEN** el usuario marca 2 fases como logradas el mismo día en que crea el objetivo
- **THEN** muestra "Aún no hay datos para estimar"
