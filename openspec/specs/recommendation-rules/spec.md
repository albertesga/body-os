# recommendation-rules Specification

## Purpose

Definir las seis reglas (estancamiento, volumen, recuperación, diferencia entre lados, objetivo sin progreso y potencia): cuándo se activan y qué datos y opciones muestran.

## Requirements

### Requirement: Disparo de estancamiento
La regla `exercise-stagnation` SHALL activarse para un ejercicio cuando en las últimas
`stagnation_weeks` semanas (3, criterio de producto) hay al menos `stagnation_min_sessions`
sesiones cerradas (3, heurística de práctica habitual) y al menos una en las 2 × `stagnation_weeks`
semanas anteriores (criterio de producto), y la mejor marca de la ventana no supera la mejor
de ese periodo anterior del mismo tipo a la precisión mostrada.

#### Scenario: Press de banca estancado
- **WHEN** las 3 sesiones de las últimas 3 semanas tienen e1RM 80, 80 y 77,5 kg y la mejor anterior es 80 kg
- **THEN** aparece una recomendación de estancamiento del press de banca

#### Scenario: Mejora en la ventana
- **WHEN** la última sesión tiene e1RM 82,5 kg y la mejor anterior es 80 kg
- **THEN** no hay recomendación de estancamiento para ese ejercicio

#### Scenario: Pocas sesiones
- **WHEN** solo hay 2 sesiones en la ventana
- **THEN** no se activa la regla

### Requirement: Contenido de estancamiento
La recomendación de estancamiento SHALL mostrar hasta 8 sesiones del ejercicio con su marca,
mejor serie y RIR medio, y sugerir revisar carga, repeticiones, técnica, recuperación o
volumen.

#### Scenario: Historial y sugerencias
- **WHEN** se abre una recomendación de estancamiento con 4 sesiones
- **THEN** se ven las 4 sesiones con marca y RIR medio y las 5 sugerencias

### Requirement: Disparo de déficit de volumen
La regla `volume-deficit` SHALL activarse para un grupo muscular cuando sus series directas
hechas quedan por debajo de su referencia en cada una de las últimas `volume_weeks` semanas
completas (2, criterio de producto). La referencia es el objetivo semanal del grupo o, sin
objetivo, las series directas planificadas esa semana.

#### Scenario: Espalda por debajo del objetivo
- **WHEN** el objetivo de espalda es 10 series directas y las dos últimas semanas se hicieron 6 y 7
- **THEN** aparece una recomendación de déficit de volumen de espalda

#### Scenario: Sin objetivo ni plan
- **WHEN** un grupo no tiene objetivo ni series planificadas
- **THEN** la regla no se evalúa para ese grupo

### Requirement: Contenido de déficit de volumen
La recomendación de volumen SHALL mostrar el déficit por semana, las series directas e
indirectas por separado y la referencia usada, y sugerir hasta 3 ejercicios alternativos con
músculo principal en el grupo que no estén en el plan activo ni se hayan hecho en esas semanas,
sumar 1–2 series a un ejercicio actual (criterio de producto) o mantener el volumen. MUST NOT añadir series ni ejercicios por sí misma.

#### Scenario: Déficit mostrado
- **WHEN** la espalda tiene objetivo 10 y se hicieron 6 y 7 directas
- **THEN** se muestra "déficit de 4 y 3 series", las indirectas aparte y hasta 3 alternativas

### Requirement: Disparo de deterioro repetido
La regla `recovery-decline` SHALL activarse cuando series de al menos `recovery_min_series`
métricas distintas (2; los dos lados de un test cuentan como una) empeoran en sus últimos `recovery_declines` cambios consecutivos (2), con el último dato en
los últimos `recovery_window_days` días (28); criterio de producto. Cuentan las métricas de
evaluación con sentido de mejora fuera de potencia y velocidad, y el e1RM de entrenamiento.

#### Scenario: Dos series empeoran
- **WHEN** la prensión manual baja en sus dos últimas medidas y el e1RM de sentadilla en sus dos últimas sesiones, en los últimos 28 días
- **THEN** aparece una recomendación de recuperación

#### Scenario: Dentro del error de medición
- **WHEN** una de las caídas está dentro del MDC95 verificado de la métrica
- **THEN** esa serie no cuenta como deterioro

#### Scenario: Métrica neutra
- **WHEN** el peso corporal sube en sus tres últimas medidas
- **THEN** no cuenta como deterioro

### Requirement: Contenido de recuperación
La recomendación de recuperación SHALL mostrar la tendencia de cada serie, las sesiones de
los últimos 14 días (series completadas, RIR frente al objetivo, días de descanso entre
sesiones y descanso real entre series si se registró), preguntar por la fatiga (1–5,
opcional) y sugerir evaluar la recuperación, con derivación a un profesional ante dolor u
otros síntomas.

#### Scenario: Revisión de sesiones y fatiga
- **WHEN** se abre una recomendación de recuperación
- **THEN** se ven las tendencias, las sesiones recientes con descanso y RIR, y la pregunta de fatiga opcional

### Requirement: Disparo de diferencia entre lados
La regla `side-difference` SHALL activarse para una métrica por lados no ordinal cuando el
último resultado con ambos lados tiene |D−I| / max(D, I) igual o mayor que `asymmetry_pct`
(10 %, criterio de producto sin fuente) y la diferencia supera la precisión mostrada.

#### Scenario: Salto unilateral
- **WHEN** el último salto a una pierna mide 150 cm derecha y 130 cm izquierda
- **THEN** aparece una recomendación de diferencia entre lados

#### Scenario: Unidades ordinales
- **WHEN** la métrica es ordinal (progresión de puente)
- **THEN** la regla no se evalúa

### Requirement: Contenido de diferencia entre lados
La recomendación SHALL mostrar ambos lados, la diferencia, la evolución de cada lado en hasta
4 resultados y la tendencia de la diferencia solo con 3 o más; si hay error verificado y no
se supera, lo dirá. MUST NOT diagnosticar ni atribuirla a una lesión, y SHALL incluir "No es un diagnóstico. Una
diferencia entre lados no indica por sí sola un problema; si hay dolor o molestias, consulta a un profesional sanitario."

#### Scenario: Comparar tendencias
- **WHEN** hay 3 resultados con ambos lados
- **THEN** se muestra "diferencia 20 cm (13 %)", la evolución de cada lado, la tendencia de la diferencia y el aviso

### Requirement: Disparo de objetivo estancado
La regla `goal-stalled` SHALL activarse para un objetivo abierto creado hace al menos
`goal_stall_weeks` semanas (4, criterio de producto) sin etapa lograda, hito logrado ni
mejora del valor actual en ese tiempo.

#### Scenario: Objetivo reciente
- **WHEN** el objetivo se creó hace 2 semanas
- **THEN** la regla no se activa

#### Scenario: Sin intentos
- **WHEN** un objetivo de 6 semanas no tiene intentos en las últimas 4
- **THEN** la recomendación dice "sin intentos registrados" en lugar de "estancado"

### Requirement: Siguiente escalón
La recomendación de objetivo SHALL mostrar etapas o hitos con fecha e intentos de la ventana,
y proponer la siguiente etapa o hito pendiente; con criterio numérico y mejor intento por
debajo, un escalón intermedio en el punto medio redondeado hacia arriba a 1 s o 1 repetición,
rotulado criterio de producto. MUST NOT añadir etapas ni cambiar el objetivo por sí misma.

#### Scenario: L-sit parado
- **WHEN** un objetivo de L-sit lleva 5 semanas en "L-sit de 10 segundos" con mejor intento de 7 s
- **THEN** se propone un escalón intermedio de 9 s que el usuario puede añadir como etapa propia

### Requirement: Disparo de caída de potencia
La regla `power-decline` SHALL activarse para una serie de saltos, lanzamiento, sprint o
agilidad que empeora en sus últimos `power_declines` cambios consecutivos (2) con el último
dato en los últimos `power_window_days` días (60); criterio de producto. Un cambio dentro del
error verificado no cuenta y nunca se comparan métodos de cronometraje distintos.

#### Scenario: Salto con contramovimiento
- **WHEN** el CMJ medido con el mismo método baja de 40 a 38 y a 36 cm en 50 días
- **THEN** aparece una recomendación de potencia

#### Scenario: Métodos distintos
- **WHEN** las medidas del sprint usan métodos de cronometraje distintos
- **THEN** no se comparan entre sí

### Requirement: Contenido de caída de potencia
La recomendación SHALL mostrar la serie y las condiciones registradas de cada medida y
advertir "Puede deberse a fatiga o a cambios en las condiciones del test. No indica por sí
solo falta de fuerza." MUST NOT concluir falta de fuerza. Si el e1RM de entrenamiento del
periodo se mantiene o mejora, SHALL mostrarse como dato.

#### Scenario: Advertencia con condiciones
- **WHEN** se abre la recomendación del CMJ
- **THEN** se ven las tres medidas con hora, calentamiento y superficie, y la advertencia, sin concluir falta de fuerza
