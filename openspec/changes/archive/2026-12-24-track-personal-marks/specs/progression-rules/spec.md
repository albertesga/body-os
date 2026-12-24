## MODIFIED Requirements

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
