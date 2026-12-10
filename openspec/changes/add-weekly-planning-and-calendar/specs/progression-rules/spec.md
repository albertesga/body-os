## Purpose

Definir reglas de progresión configurables y explicables (doble progresión, RIR por semana,
incrementos mínimos, descargas voluntarias y bloques) que se aplicarán al registrar series.

## ADDED Requirements

### Requirement: Doble progresión configurable
Cada ejercicio de una rutina SHALL poder tener una regla de doble progresión con rango de
repeticiones e incremento de carga. Dado el resultado de una sesión, el motor SHALL proponer:
subir la carga el incremento mínimo y volver al fondo del rango si todas las series llegan al
tope del rango con RIR igual o mayor que el objetivo; si no, mantener la carga y buscar más
repeticiones. Son heurísticas de práctica profesional, marcadas como tales.

#### Scenario: Subir carga
- **WHEN** la regla es 8–12 reps, RIR 2, incremento 2,5 kg y la sesión fue 3×12 con 60 kg a RIR 2
- **THEN** la propuesta es 62,5 kg a 8 reps con "subimos 2,5 kg porque hiciste 3×12 a RIR 2"

#### Scenario: Mantener
- **WHEN** con la misma regla la sesión fue 12, 11, 10 reps
- **THEN** la propuesta mantiene 60 kg y busca más repeticiones

### Requirement: Propuestas explicables y prudentes
Toda propuesta de progresión MUST incluir su explicación y MUST NOT subir carga y volumen a
la vez. Los textos MUST indicar que la progresión es opcional (ACSM 2026: no es
imprescindible para obtener beneficios).

#### Scenario: Sin doble subida
- **WHEN** la regla permitiría subir carga y añadir una serie en la misma propuesta
- **THEN** la propuesta solo sube la carga

### Requirement: Incrementos mínimos por equipamiento
La app SHALL guardar un incremento mínimo por tipo de equipamiento con valores por defecto
heurísticos (barra 2,5 kg, mancuernas 2 kg, máquina y polea 5 kg, kettlebell 4 kg) editables
por el usuario y sobrescribibles por ejercicio. Peso corporal y bandas progresan por
repeticiones.

#### Scenario: Incremento propio
- **WHEN** el usuario fija 1 kg para las mancuernas
- **THEN** las propuestas con mancuernas suben de 1 en 1 kg

### Requirement: Bloques con objetivo y RIR por semana
El usuario SHALL poder crear un bloque con fecha de inicio, duración en semanas (1–16),
objetivo y RIR objetivo por semana (p. ej. 3, 2, 2, 1). Durante el bloque, la prescripción
mostrada de cada sesión SHALL usar el RIR de su semana. Solo un bloque activo a la vez.

#### Scenario: RIR por semana
- **WHEN** un bloque de 4 semanas tiene RIR 3, 2, 2, 1 y la sesión cae en la semana 4
- **THEN** la sesión muestra RIR objetivo 1

### Requirement: Descargas voluntarias
El usuario SHALL poder marcar una semana como descarga. La app SHALL mostrar entonces una
prescripción reducida propuesta (≈40–50 % menos series, heurística) en las sesiones de esa
semana, sin modificar las rutinas. Las descargas MUST NOT programarse automáticamente; la app
MAY sugerirlas como opción, marcadas como heurística.

#### Scenario: Semana de descarga
- **WHEN** el usuario marca como descarga una semana con Workout A de 3 series por ejercicio
- **THEN** la sesión de esa semana muestra 2 series propuestas y la rutina A sigue con 3
