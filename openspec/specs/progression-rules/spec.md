# progression-rules Specification

## Purpose

Mostrar al completar cada ejercicio cómo ha ido frente a la mejor marca anterior y
recomendar, de forma explicable y opcional, la carga y el objetivo de la próxima sesión.

## Requirements

### Requirement: Resumen al completar un ejercicio
Al completar la última serie planificada de un ejercicio (o al pulsar "Ejercicio
terminado"), la app SHALL mostrar: mejor marca anterior, marca actual, diferencia entre ambas, carga
recomendada para la próxima sesión y objetivo de repeticiones. La marca es el e1RM si hay
series válidas (ver `strength-estimation`); si no, la mejor carga × repeticiones (también el
lastre en peso corporal), o las mejores repeticiones. La comparación MUST usar solo sesiones
anteriores del mismo `exercise_id`.

#### Scenario: Nueva mejor marca
- **WHEN** la mejor marca anterior del press de banca es e1RM ≈ 80 kg y hoy hizo 70 kg × 6 a RIR 2 (≈ 87,5 kg)
- **THEN** ve "Anterior ≈ 80 kg · Hoy ≈ 87,5 kg · +7,5 kg (estimación)"

#### Scenario: Primera vez
- **WHEN** el ejercicio no tiene sesiones anteriores
- **THEN** ve "Primera sesión registrada" sin incremento

#### Scenario: Dominadas con más lastre
- **WHEN** la mejor marca anterior es 15 kg × 5 y hoy hizo 20 kg × 5
- **THEN** ve +5 kg, no menos repeticiones que en una sesión sin lastre

### Requirement: Doble progresión
Para ejercicios con rango de repeticiones, la recomendación SHALL seguir la doble progresión
(heurística de práctica profesional, training-programming, marcada como tal): si todas las
series de trabajo llegaron al tope del rango con RIR igual o mayor que el objetivo, subir la
carga el incremento mínimo y volver al fondo del rango; si no, mantener la carga y buscar
una repetición más en las series por debajo del tope.

#### Scenario: Subir carga
- **WHEN** el rango es 8–12, RIR objetivo 2, incremento 2,5 kg y la sesión fue 3×12 con 60 kg a RIR 2
- **THEN** la recomendación es 62,5 kg × 8 con "Subimos 2,5 kg porque hiciste 3×12 a RIR 2"

#### Scenario: Mantener
- **WHEN** con la misma regla la sesión fue 12, 11, 10 con 60 kg
- **THEN** la recomendación es 60 kg con objetivo 12, 12, 11

#### Scenario: Peso corporal con lastre
- **WHEN** el rango es 8–12 y la sesión de dominadas fue 3×8 con 20 kg
- **THEN** la recomendación mantiene 20 kg y busca una repetición más

#### Scenario: Peso corporal
- **WHEN** el ejercicio es de peso corporal sin lastre
- **THEN** la recomendación solo cambia repeticiones y lo explica

### Requirement: Mantener si fue más duro de lo previsto
Si alguna serie de trabajo quedó 2 o más RIR por debajo del objetivo, la recomendación SHALL
mantener la carga aunque se cumpla el tope del rango (heurística, training-programming).

#### Scenario: Demasiado duro
- **WHEN** el RIR objetivo es 2 y la sesión fue 3×12 con la última serie a RIR 0
- **THEN** la recomendación mantiene la carga y lo explica

### Requirement: Recomendaciones prudentes y explicables
Toda recomendación MUST incluir su explicación con los datos concretos, MUST NOT subir carga
y volumen (series) a la vez, y MUST indicar que progresar es opcional (ACSM 2026: la
progresión no es imprescindible para obtener beneficios). Si alguna serie del ejercicio
tiene dolor registrado, la recomendación MUST NOT subir la carga y SHALL mostrar el texto de
derivación. Los ejercicios por tiempo o sin rango no reciben recomendación automática.

#### Scenario: Con dolor
- **WHEN** la sesión cumplía la regla de subir pero una serie tiene dolor 4
- **THEN** la recomendación mantiene la carga y muestra "Has registrado molestias: no subimos carga. Si persisten, consulta a un profesional sanitario"

### Requirement: Incrementos mínimos por equipamiento
La app SHALL guardar un incremento mínimo de carga por tipo de equipamiento con valores por
defecto heurísticos (barra 2,5 kg, mancuernas 2 kg, máquina y polea 5 kg, kettlebell 4 kg),
editables en ajustes y sobrescribibles por ejercicio. Validación en Rust: 0,25–20 kg.

#### Scenario: Incremento propio
- **WHEN** el usuario fija 1 kg para las mancuernas
- **THEN** las recomendaciones con mancuernas suben de 1 en 1 kg

### Requirement: Aceptar o rechazar
Cada recomendación SHALL poder aceptarse, rechazarse o editarse antes de aceptar. Aceptada,
su carga y repeticiones SHALL rellenar las series de ese ejercicio en la próxima sesión y
mostrarse como "Objetivo aceptado". Rechazada, la próxima sesión usa el último resultado.
La decisión MUST guardarse con la sesión y MUST NOT modificar la rutina ni sus versiones.

#### Scenario: Aceptar
- **WHEN** el usuario acepta 62,5 kg × 8 para el press de banca
- **THEN** en la siguiente sesión con press de banca las series aparecen rellenas con 62,5 kg × 8 y Workout A no tiene versión nueva

#### Scenario: Rechazar
- **WHEN** el usuario rechaza la recomendación
- **THEN** la siguiente sesión propone la carga y repeticiones de la última vez
