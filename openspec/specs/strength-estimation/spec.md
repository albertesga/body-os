# strength-estimation Specification

## Purpose

Estimar el 1RM a partir de series registradas solo cuando los datos lo permiten, mostrarlo
siempre como estimación y comparar el progreso del mismo ejercicio en el tiempo.

## Requirements

### Requirement: e1RM con Epley y criterio de validez
La app SHALL estimar el 1RM con Epley, `e1RM = carga × (1 + reps_efectivas / 30)`, con
`reps_efectivas = reps + RIR` y `e1RM = carga` si `reps_efectivas = 1` (fitness-assessments).
Una serie MUST ser válida solo si no es de calentamiento, el ejercicio es de carga externa en
kilos (no bandas ni lanzamientos),
carga > 0, reps ≥ 1, `reps_efectivas ≤ 10` (Reynolds et al. 2006, JSCR 20(3):584–592) y RIR
≤ 2 o sin registrar. Si no es válida, la app SHALL mostrar el motivo en lugar de un número.

#### Scenario: Serie válida
- **WHEN** la serie es 100 kg × 5 a RIR 1 en press de banca
- **THEN** el e1RM es 120 kg, mostrado como "1RM estimado ≈ 120 kg (estimación, no es un test)"

#### Scenario: Demasiadas repeticiones
- **WHEN** la serie es 60 kg × 15
- **THEN** no se muestra e1RM y se indica "Más de 10 repeticiones: estimación poco fiable"

#### Scenario: Lejos del fallo
- **WHEN** la serie es 80 kg × 5 a RIR 4
- **THEN** no se muestra e1RM y se indica "Lejos del fallo (RIR > 2)"

#### Scenario: Peso corporal
- **WHEN** el ejercicio es una flexión de peso corporal
- **THEN** no se calcula e1RM y la marca se expresa en repeticiones

#### Scenario: Dominadas con lastre
- **WHEN** la serie es de dominadas o fondos con 20 kg de lastre
- **THEN** no se calcula e1RM, porque el lastre no es toda la carga, y la marca se expresa en repeticiones y lastre

### Requirement: Serie sin RIR
Si la serie no tiene RIR registrado, el e1RM SHALL calcularse con las repeticiones hechas y
marcarse "sin RIR: puede infraestimar". El RPE MUST NOT convertirse en RIR para este cálculo.

#### Scenario: Solo RPE
- **WHEN** la serie es 100 kg × 5 con RPE 9 y sin RIR
- **THEN** el e1RM es ≈ 116,7 kg mostrado como ≈ 115 kg con incremento 2,5 kg y la marca "sin RIR: puede infraestimar"

### Requirement: Comparabilidad solo dentro del mismo ejercicio
Los e1RM, récords y tendencias MUST calcularse y compararse solo dentro del mismo
`exercise_id`. Variantes, sustitutos y ejercicios propios basados en otro MUST NOT
mezclarse, porque la relación entre repeticiones y % de 1RM cambia según el ejercicio
(Nuzzo et al. 2024, Sports Med 54(2):303–321). La UI SHALL mostrarlo con el texto "Solo se
compara con el mismo ejercicio".

#### Scenario: Sustituto no se mezcla
- **WHEN** el usuario hizo sentadilla trasera el lunes y prensa como sustituto el jueves
- **THEN** la progresión de sentadilla trasera no incluye la sesión del jueves

### Requirement: Valor del día y presentación
El e1RM de una sesión para un ejercicio SHALL ser el mayor de sus series válidas, redondeado
hacia abajo al incremento de carga del ejercicio, siempre etiquetado como estimación y
distinguible de cargas medidas (línea discontinua en gráficos). El cálculo MUST vivir en
Rust con `metric_version = 1`.

#### Scenario: Redondeo al incremento
- **WHEN** la mejor serie da 121,3 kg y el incremento es 2,5 kg
- **THEN** se muestra ≈ 120 kg

### Requirement: Progresión de un ejercicio
La app SHALL mostrar por ejercicio la serie temporal de sesiones y de marcas apuntadas a mano con:
e1RM (si hay series válidas), mejor carga con sus repeticiones, repeticiones totales y series
completadas; en los ejercicios por tiempo, la mayor duración. Cada punto MUST distinguir si es un
entrenamiento o una marca. Con menos de 3 registros MUST indicarse que no hay datos suficientes para
hablar de tendencia (performance-analytics).

#### Scenario: Pocas sesiones
- **WHEN** el press de banca tiene 2 sesiones registradas
- **THEN** se muestran los 2 puntos y "Aún no hay datos suficientes para ver una tendencia"

#### Scenario: Marca en la tabla
- **WHEN** el press de banca tiene una marca apuntada a mano
- **THEN** su fila dice "Marca" junto a la fecha

### Requirement: Comparar periodos
El usuario SHALL poder comparar el mismo ejercicio en dos periodos y ver por periodo:
sesiones, mejor e1RM, mejor carga por repeticiones, repeticiones totales, tonelaje y la
diferencia. Con menos de 3 sesiones en algún periodo MUST decir "dentro de la variabilidad
normal o sin datos suficientes" sin afirmar mejora; con 3 o más SHALL advertir que no se
sabe si supera la variabilidad normal.

#### Scenario: Comparación válida
- **WHEN** el usuario compara el press de banca de septiembre (4 sesiones, mejor e1RM 100 kg) con noviembre (5 sesiones, 107,5 kg)
- **THEN** ve +7,5 kg de e1RM estimado entre periodos, etiquetado como estimación y con el aviso de que no se sabe si supera la variabilidad normal
