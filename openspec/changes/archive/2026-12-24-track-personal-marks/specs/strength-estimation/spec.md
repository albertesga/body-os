## MODIFIED Requirements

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
